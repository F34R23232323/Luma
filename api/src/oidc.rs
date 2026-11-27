use crate::{
    auth,
    error::{Error, Result},
    identity,
    state::{hash, App},
};
use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    Json,
};
use openidconnect::{
    core::{CoreClient, CoreProviderMetadata, CoreResponseType},
    AccessTokenHash, AuthenticationFlow, AuthorizationCode, ClientId, ClientSecret, CsrfToken,
    IssuerUrl, Nonce, OAuth2TokenResponse, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

fn http() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(Error::internal)
}
fn issuer() -> Result<IssuerUrl> {
    let raw = std::env::var("OIDC_ISSUER")
        .map_err(|_| Error::bad("Single sign-on is not configured."))?;
    let url = url::Url::parse(&raw).map_err(|_| Error::bad("Invalid OIDC issuer."))?;
    if url.scheme() != "https" && std::env::var("OIDC_ALLOW_HTTP").ok().as_deref() != Some("true") {
        return Err(Error::bad("OIDC requires HTTPS."));
    }
    IssuerUrl::new(raw).map_err(Error::internal)
}
async fn provider() -> Result<CoreProviderMetadata> {
    CoreProviderMetadata::discover_async(issuer()?, &http()?)
        .await
        .map_err(|_| {
            Error(
                StatusCode::BAD_GATEWAY,
                "The sign-on provider could not be reached.".into(),
            )
        })
}
fn client_id() -> Result<ClientId> {
    Ok(ClientId::new(std::env::var("OIDC_CLIENT_ID").map_err(
        |_| Error::bad("OIDC_CLIENT_ID is not configured."),
    )?))
}
fn secret() -> Option<ClientSecret> {
    std::env::var("OIDC_CLIENT_SECRET")
        .ok()
        .map(ClientSecret::new)
}
fn redirect(app: &App) -> Result<RedirectUrl> {
    RedirectUrl::new(format!("{}/api/v1/auth/oidc/callback", app.public_url))
        .map_err(Error::internal)
}
#[derive(Serialize, Deserialize)]
struct Pending {
    nonce: String,
    verifier: String,
    link_user: Option<Uuid>,
    session_hash: Option<String>,
}
async fn begin(app: &App, link_user: Option<Uuid>, h: &HeaderMap) -> Result<(HeaderMap, String)> {
    let client = CoreClient::from_provider_metadata(provider().await?, client_id()?, secret())
        .set_redirect_uri(redirect(app)?);
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, state, nonce) = client
        .authorize_url(
            AuthenticationFlow::<CoreResponseType>::AuthorizationCode,
            CsrfToken::new_random,
            Nonce::new_random,
        )
        .add_scope(Scope::new("email".into()))
        .add_scope(Scope::new("profile".into()))
        .set_pkce_challenge(challenge)
        .url();
    let pending = Pending {
        nonce: nonce.secret().clone(),
        verifier: verifier.secret().clone(),
        link_user,
        session_hash: link_user.map(|_| crate::accounts::current_hash(h)),
    };
    let encrypted = identity::seal(
        app,
        &serde_json::to_string(&pending).map_err(Error::internal)?,
    )?;
    redis::cmd("SET")
        .arg(format!("oidc:{}", hash(state.secret())))
        .arg(encrypted)
        .arg("EX")
        .arg(300)
        .query_async::<()>(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        format!(
            "luma_oidc={}; Path=/api/v1/auth/oidc; HttpOnly; SameSite=Lax; Max-Age=300{}",
            state.secret(),
            if app.secure { "; Secure" } else { "" }
        )
        .parse()
        .map_err(Error::internal)?,
    );
    Ok((headers, url.to_string()))
}
pub async fn start(State(app): State<App>, h: HeaderMap) -> Result<Response> {
    let (headers, url) = begin(&app, None, &h).await?;
    Ok((headers, Redirect::temporary(&url)).into_response())
}
pub async fn link(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<crate::mfa::Password>,
) -> Result<(HeaderMap, Json<Value>)> {
    let u = auth::write_user(&app, &h).await?;
    identity::verify_password(&app, u.id, &p.password).await?;
    let (headers, url) = begin(&app, Some(u.id), &h).await?;
    Ok((headers, Json(json!({"url":url}))))
}
#[derive(Deserialize)]
pub struct Callback {
    pub code: Option<String>,
    pub state: String,
    pub error: Option<String>,
}
pub async fn callback(
    State(app): State<App>,
    h: HeaderMap,
    Query(q): Query<Callback>,
) -> Result<Response> {
    let cookie = h
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.split(';')
                .find_map(|s| s.trim().strip_prefix("luma_oidc="))
        })
        .ok_or_else(Error::unauthorized)?;
    if q.state.len() > 256 || hash(cookie) != hash(&q.state) {
        return Err(Error::unauthorized());
    }
    let raw: Option<String> = redis::cmd("GETDEL")
        .arg(format!("oidc:{}", hash(&q.state)))
        .query_async(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    let pending: Pending = serde_json::from_str(&identity::unseal(
        &app,
        &raw.ok_or_else(Error::unauthorized)?,
    )?)
    .map_err(Error::internal)?;
    if q.error.is_some() {
        return Ok(Redirect::to("/?signin=cancelled").into_response());
    }
    let client = CoreClient::from_provider_metadata(provider().await?, client_id()?, secret())
        .set_redirect_uri(redirect(&app)?);
    let token = client
        .exchange_code(AuthorizationCode::new(
            q.code.ok_or_else(Error::unauthorized)?,
        ))
        .map_err(|_| Error::bad("OIDC token endpoint is unavailable."))?
        .set_pkce_verifier(PkceCodeVerifier::new(pending.verifier))
        .request_async(&http()?)
        .await
        .map_err(|_| Error::unauthorized())?;
    let id_token = token
        .extra_fields()
        .id_token()
        .ok_or_else(Error::unauthorized)?;
    let verifier = client.id_token_verifier();
    let claims = id_token
        .claims(&verifier, &Nonce::new(pending.nonce))
        .map_err(|_| Error::unauthorized())?;
    if let Some(expected) = claims.access_token_hash() {
        let actual = AccessTokenHash::from_token(
            token.access_token(),
            id_token.signing_alg().map_err(|_| Error::unauthorized())?,
            id_token
                .signing_key(&verifier)
                .map_err(|_| Error::unauthorized())?,
        )
        .map_err(|_| Error::unauthorized())?;
        if actual != *expected {
            return Err(Error::unauthorized());
        }
    }
    if claims.email_verified() != Some(true) {
        return Err(Error::bad(
            "Your identity provider must verify your email address.",
        ));
    }
    let email = claims
        .email()
        .ok_or_else(|| Error::bad("The identity provider did not return an email address."))?
        .as_str()
        .to_lowercase();
    let issuer = issuer()?.as_str().to_owned();
    let subject = claims.subject().as_str();
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(17042029)")
        .execute(&mut *tx)
        .await?;
    let existing: Option<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM oidc_identities WHERE issuer=$1 AND subject=$2")
            .bind(&issuer)
            .bind(subject)
            .fetch_optional(&mut *tx)
            .await?;
    let id = if let Some(link_user) = pending.link_user {
        let u = auth::user(&app, &h).await?;
        if u.id != link_user
            || pending.session_hash.as_deref() != Some(crate::accounts::current_hash(&h).as_str())
        {
            return Err(Error::unauthorized());
        }
        if existing.is_some_and(|id| id != u.id) {
            return Err(Error::bad(
                "This identity is already linked to another account.",
            ));
        }
        u.id
    } else if let Some(id) = existing {
        id
    } else {
        // An email claim must never silently attach an identity to a pre-existing account.
        let email_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email=$1)")
                .bind(&email)
                .fetch_one(&mut *tx)
                .await?;
        if email_exists {
            return Err(Error::bad(
                "Sign in with your existing method, then link single sign-on in Account security.",
            ));
        }
        let policy = identity::Policy::load(&app).await?;
        if !["public", "approval"].contains(&policy.registration.as_str()) {
            return Err(Error::bad(
                "Registration is closed. Link an existing account before using single sign-on.",
            ));
        }
        let id = Uuid::new_v4();
        let name = claims
            .name()
            .and_then(|v| v.get(None))
            .map(|v| v.as_str())
            .unwrap_or(&email)
            .chars()
            .take(80)
            .collect::<String>();
        let ph = identity::password_hash(crate::state::token()).await?;
        sqlx::query("INSERT INTO users(id,name,email,password_hash,email_verified,approved) VALUES($1,$2,$3,$4,true,$5)").bind(id).bind(name).bind(&email).bind(ph).bind(policy.registration!="approval").execute(&mut *tx).await?;
        id
    };
    sqlx::query("INSERT INTO oidc_identities(issuer,subject,user_id) VALUES($1,$2,$3) ON CONFLICT(issuer,subject) DO NOTHING").bind(issuer).bind(subject).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id=$1 AND NOT disabled AND approved AND email_verified)").bind(id).fetch_one(&app.db).await?;
    if !active {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "This account is disabled or awaiting approval.".into(),
        ));
    }
    let mfa: bool = sqlx::query_scalar("SELECT totp_secret IS NOT NULL FROM users WHERE id=$1")
        .bind(id)
        .fetch_one(&app.db)
        .await?;
    if mfa && pending.link_user.is_none() {
        let challenge = crate::state::token();
        redis::cmd("SET")
            .arg(format!("mfa-login:{}", hash(&challenge)))
            .arg(id.to_string())
            .arg("EX")
            .arg(300)
            .query_async::<()>(&mut app.redis.clone())
            .await
            .map_err(Error::internal)?;
        let mut headers = HeaderMap::new();
        headers.insert(
            header::SET_COOKIE,
            "luma_oidc=; Path=/api/v1/auth/oidc; HttpOnly; SameSite=Lax; Max-Age=0"
                .parse()
                .unwrap(),
        );
        return Ok((headers, Redirect::to(&format!("/#mfa={challenge}"))).into_response());
    }
    crate::lifecycle::login_event(&app, id, "oidc", true, &h).await;
    let (mut headers, _) = auth::session(&app, id, &h).await?;
    headers.append(
        header::SET_COOKIE,
        "luma_oidc=; Path=/api/v1/auth/oidc; HttpOnly; SameSite=Lax; Max-Age=0"
            .parse()
            .unwrap(),
    );
    Ok((headers, Redirect::to("/")).into_response())
}
pub async fn identities(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let linked: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM oidc_identities WHERE user_id=$1)")
            .bind(u.id)
            .fetch_one(&app.db)
            .await?;
    Ok(Json(
        json!({"configured":std::env::var("OIDC_ISSUER").is_ok(),"linked":linked}),
    ))
}
