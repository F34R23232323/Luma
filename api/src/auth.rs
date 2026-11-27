use crate::{
    error::{Error, Result},
    state::{hash, token, App},
};
use argon2::{password_hash::PasswordHash, Argon2, PasswordVerifier};
use axum::{
    extract::{ConnectInfo, State},
    http::{header, HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::SocketAddr;
use uuid::Uuid;
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
    pub quota: i64,
    pub settings: Value,
    pub avatar_image: Option<String>,
    pub permissions: Vec<String>,
}
pub async fn user(app: &App, h: &HeaderMap) -> Result<User> {
    if let Some(raw) = crate::identity::bearer(h) {
        return crate::identity::token_user(app, raw).await;
    }
    let raw = h
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.split(';')
                .find_map(|p| p.trim().strip_prefix("luma_session="))
        })
        .ok_or_else(Error::unauthorized)?;
    let token_hash = hash(raw);
    let u = sqlx::query_as::<_,User>("SELECT u.id,u.name,u.email,u.role,u.quota,u.settings,u.avatar_image,(SELECT permissions FROM roles WHERE name=u.role) AS permissions FROM users u JOIN sessions s ON u.id=s.user_id WHERE s.token_hash=$1 AND s.expires_at>now() AND NOT u.disabled AND u.approved AND u.email_verified") .bind(&token_hash).fetch_optional(&app.db).await?.ok_or_else(Error::unauthorized)?;
    sqlx::query("UPDATE sessions SET last_used_at=now() WHERE token_hash=$1 AND last_used_at<now()-interval '5 minutes'").bind(token_hash).execute(&app.db).await?;
    Ok(u)
}
pub fn csrf(app: &App, h: &HeaderMap) -> Result<()> {
    if h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(app.public_url.as_str()) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Request origin was not accepted.".into(),
        ));
    }
    Ok(())
}
pub async fn write_user(app: &App, h: &HeaderMap) -> Result<User> {
    if crate::identity::bearer(h).is_none() {
        csrf(app, h)?;
    }
    user(app, h).await
}
pub async fn rate(app: &App, key: &str, limit: i64, seconds: i64) -> Result<()> {
    let mut conn = app.redis.clone();
    let n:i64=redis::Script::new("local n=redis.call('INCR',KEYS[1]); if n==1 then redis.call('EXPIRE',KEYS[1],ARGV[1]) end; return n").key(key).arg(seconds).invoke_async(&mut conn).await.map_err(Error::internal)?;
    if n > limit {
        Err(Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many requests. Please try again later.".into(),
        ))
    } else {
        Ok(())
    }
}
#[derive(Deserialize)]
pub struct Credentials {
    pub email: String,
    pub password: String,
    pub name: Option<String>,
    pub setup_token: Option<String>,
}
pub async fn status(State(app): State<App>) -> Result<Json<Value>> {
    let initialized = crate::onboarding::initialized(&app).await?;
    let policy = crate::identity::Policy::load(&app).await?;
    let brand = crate::branding::effective(&app).await?;
    Ok(Json(
        json!({"initialized":initialized,"name":brand.name,"accent":brand.accent,"branding":brand,"max_upload_size":if policy.max_upload_bytes>0{policy.max_upload_bytes.min(app.config.uploads.max_file_bytes)}else{app.config.uploads.max_file_bytes},"registration":policy.registration,"email_available":crate::identity::mail_available(),"username_login":policy.username_login,"oidc_available":std::env::var("OIDC_ISSUER").is_ok(),"announcements":policy.announcements,"maintenance":policy.maintenance,"comments":policy.comments,"explore":policy.explore,"guest_uploads":policy.guest_uploads&&policy.guest_owner.is_some(),"upload_requests":policy.upload_requests}),
    ))
}
pub(crate) fn validate(c: &Credentials) -> Result<()> {
    if c.password.len() < 12
        || c.password.len() > 128
        || !c.email.contains('@')
        || c.email.len() > 254
    {
        return Err(Error::bad(
            "Use a valid email and a password of 12–128 characters.",
        ));
    }
    Ok(())
}
pub async fn session(app: &App, id: Uuid, headers: &HeaderMap) -> Result<(HeaderMap, Json<Value>)> {
    let t = token();
    let label: String = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("API client")
        .chars()
        .take(160)
        .collect();
    sqlx::query("INSERT INTO sessions(token_hash,user_id,expires_at,label) VALUES($1,$2,now()+$3*interval '1 day',$4)").bind(hash(&t)).bind(id).bind(app.config.security.session_days).bind(label).execute(&app.db).await?;
    let mut h = HeaderMap::new();
    h.insert(
        header::SET_COOKIE,
        format!(
            "luma_session={t}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
            app.config.security.session_days * 86400,
            if app.secure { "; Secure" } else { "" }
        )
        .parse()
        .unwrap(),
    );
    Ok((h, Json(json!({"success":true}))))
}
pub async fn login(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(c): Json<Credentials>,
) -> Result<(HeaderMap, Json<Value>)> {
    csrf(&app, &h)?;
    rate(&app, &format!("login-ip:{}", peer.ip()), 300, 900).await?;
    rate(
        &app,
        &format!("login-account:{}", hash(c.email.trim().to_lowercase())),
        app.config.security.login_attempts,
        900,
    )
    .await?;
    if c.password.len() > 128 || c.email.len() > 254 {
        return Err(Error::unauthorized());
    }
    let policy = crate::identity::Policy::load(&app).await?;
    let row: Option<(Uuid, String, bool, bool, bool)> =
        sqlx::query_as("SELECT id,password_hash,email_verified,approved,totp_secret IS NOT NULL FROM users WHERE (email=$1 OR ($2 AND lower(username)=$1)) AND NOT disabled")
            .bind(c.email.trim().to_lowercase())
            .bind(policy.username_login)
            .fetch_optional(&app.db)
            .await?;
    let (id, ph, verified, approved, mfa) = row.ok_or_else(|| {
        Error(
            StatusCode::UNAUTHORIZED,
            "Email or password is incorrect.".into(),
        )
    })?;
    let valid = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&ph).is_ok_and(|p| {
            Argon2::default()
                .verify_password(c.password.as_bytes(), &p)
                .is_ok()
        })
    })
    .await
    .map_err(Error::internal)?;
    if !valid {
        crate::lifecycle::login_event(&app, id, "password", false, &h).await;
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "Email or password is incorrect.".into(),
        ));
    }
    if !verified {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Verify your email address before signing in.".into(),
        ));
    }
    if !approved {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Your account is waiting for administrator approval.".into(),
        ));
    }
    if mfa {
        let challenge = token();
        redis::cmd("SET")
            .arg(format!("mfa-login:{}", hash(&challenge)))
            .arg(id.to_string())
            .arg("EX")
            .arg(300)
            .query_async::<()>(&mut app.redis.clone())
            .await
            .map_err(Error::internal)?;
        return Ok((
            HeaderMap::new(),
            Json(json!({"mfa_required":true,"challenge":challenge})),
        ));
    }
    crate::lifecycle::login_event(&app, id, "password", true, &h).await;
    session(&app, id, &h).await
}
pub async fn me(State(app): State<App>, h: HeaderMap) -> Result<Json<User>> {
    Ok(Json(user(&app, &h).await?))
}
pub async fn logout(State(app): State<App>, h: HeaderMap) -> Result<(HeaderMap, Json<Value>)> {
    let u = write_user(&app, &h).await?;
    let raw = h
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.split(';')
                .find_map(|p| p.trim().strip_prefix("luma_session="))
        })
        .unwrap_or("");
    sqlx::query("DELETE FROM sessions WHERE token_hash=$1 AND user_id=$2")
        .bind(hash(raw))
        .bind(u.id)
        .execute(&app.db)
        .await?;
    let mut out = HeaderMap::new();
    out.insert(
        header::SET_COOKIE,
        "luma_session=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"
            .parse()
            .unwrap(),
    );
    Ok((out, Json(json!({"success":true}))))
}
pub async fn settings(
    State(app): State<App>,
    h: HeaderMap,
    Json(settings): Json<Value>,
) -> Result<Json<Value>> {
    let u = write_user(&app, &h).await?;
    if !settings.is_object() || settings.to_string().len() > 8192 {
        return Err(Error::bad("Invalid settings."));
    }
    let saved:Option<Value>=sqlx::query_scalar("UPDATE users SET settings=settings||$1 WHERE id=$2 AND octet_length((settings||$1)::text)<=16384 RETURNING settings").bind(settings).bind(u.id).fetch_optional(&app.db).await?;
    Ok(Json(saved.ok_or_else(|| {
        Error::bad("Settings exceed the 16 KB limit.")
    })?))
}
