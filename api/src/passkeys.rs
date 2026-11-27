use crate::{
    auth,
    error::{Error, Result},
    identity,
    state::{hash, token, App},
};
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use webauthn_rs::prelude::*;

fn service(app: &App) -> Result<Webauthn> {
    let origin = url::Url::parse(&app.public_url).map_err(Error::internal)?;
    let rp = origin
        .host_str()
        .ok_or_else(|| Error::bad("PUBLIC_URL needs a valid hostname."))?;
    WebauthnBuilder::new(rp, &origin)
        .map_err(Error::internal)?
        .rp_name(&app.config.branding.name)
        .build()
        .map_err(Error::internal)
}
pub async fn list(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'name',name,'created_at',created_at,'last_used_at',last_used_at) FROM passkeys WHERE user_id=$1 ORDER BY created_at").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
#[derive(Deserialize)]
pub struct Begin {
    pub name: String,
    pub password: String,
}
#[derive(Serialize, Deserialize)]
struct Registration {
    user: Uuid,
    name: String,
    state: PasskeyRegistration,
}
pub async fn register_start(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Begin>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::verify_password(&app, u.id, &p.password).await?;
    if p.name.trim().is_empty() || p.name.len() > 80 {
        return Err(Error::bad("Use a passkey name of 1–80 characters."));
    }
    let credentials: Vec<Value> =
        sqlx::query_scalar("SELECT credential FROM passkeys WHERE user_id=$1")
            .bind(u.id)
            .fetch_all(&app.db)
            .await?;
    if credentials.len() >= 20 {
        return Err(Error::bad(
            "Remove an unused passkey before adding another.",
        ));
    }
    let existing: Vec<Passkey> = credentials
        .into_iter()
        .map(serde_json::from_value)
        .collect::<std::result::Result<_, _>>()
        .map_err(Error::internal)?;
    let (challenge, state) = service(&app)?
        .start_passkey_registration(
            u.id,
            &u.email,
            &u.name,
            Some(existing.iter().map(|p| p.cred_id().clone()).collect()),
        )
        .map_err(Error::internal)?;
    let id = token();
    let state = Registration {
        user: u.id,
        name: p.name.trim().into(),
        state,
    };
    redis::cmd("SET")
        .arg(format!("passkey-register:{}", hash(&id)))
        .arg(serde_json::to_string(&state).map_err(Error::internal)?)
        .arg("EX")
        .arg(300)
        .query_async::<()>(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    Ok(Json(json!({"challenge_id":id,"options":challenge})))
}
#[derive(Deserialize)]
pub struct RegisterFinish {
    pub challenge_id: String,
    pub credential: RegisterPublicKeyCredential,
}
pub async fn register_finish(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<RegisterFinish>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let raw: Option<String> = redis::cmd("GETDEL")
        .arg(format!("passkey-register:{}", hash(&p.challenge_id)))
        .query_async(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    let state: Registration = serde_json::from_str(
        &raw.ok_or_else(|| Error::bad("Passkey challenge expired. Start again."))?,
    )
    .map_err(Error::internal)?;
    if state.user != u.id {
        return Err(Error::unauthorized());
    }
    let key = service(&app)?
        .finish_passkey_registration(&p.credential, &state.state)
        .map_err(|_| Error::bad("Your authenticator could not be verified."))?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO passkeys(id,user_id,name,credential) VALUES($1,$2,$3,$4)")
        .bind(id)
        .bind(u.id)
        .bind(state.name)
        .bind(serde_json::to_value(key).map_err(Error::internal)?)
        .execute(&app.db)
        .await?;
    app.event(u.id, None, "security", "Registered a passkey", 0)
        .await;
    Ok(Json(json!({"id":id})))
}
#[derive(Deserialize)]
pub struct Email {
    pub email: String,
}
#[derive(Serialize, Deserialize)]
struct Authentication {
    user: Uuid,
    state: PasskeyAuthentication,
}
pub async fn login_start(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Email>,
) -> Result<Json<Value>> {
    auth::csrf(&app, &h)?;
    auth::rate(
        &app,
        &format!("passkey-login:{}", hash(p.email.to_lowercase())),
        10,
        300,
    )
    .await?;
    let user: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM users WHERE email=$1 AND NOT disabled AND approved AND email_verified",
    )
    .bind(p.email.trim().to_lowercase())
    .fetch_optional(&app.db)
    .await?;
    let u = user.ok_or_else(|| Error::bad("No usable passkey was found for this account."))?;
    let values: Vec<Value> = sqlx::query_scalar("SELECT credential FROM passkeys WHERE user_id=$1")
        .bind(u)
        .fetch_all(&app.db)
        .await?;
    let keys: Vec<Passkey> = values
        .into_iter()
        .map(serde_json::from_value)
        .collect::<std::result::Result<_, _>>()
        .map_err(Error::internal)?;
    if keys.is_empty() {
        return Err(Error::bad("No usable passkey was found for this account."));
    }
    let (challenge, state) = service(&app)?
        .start_passkey_authentication(&keys)
        .map_err(Error::internal)?;
    let id = token();
    let state = Authentication { user: u, state };
    redis::cmd("SET")
        .arg(format!("passkey-login:{}", hash(&id)))
        .arg(serde_json::to_string(&state).map_err(Error::internal)?)
        .arg("EX")
        .arg(300)
        .query_async::<()>(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    Ok(Json(json!({"challenge_id":id,"options":challenge})))
}
#[derive(Deserialize)]
pub struct LoginFinish {
    pub challenge_id: String,
    pub credential: PublicKeyCredential,
}
pub async fn login_finish(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<LoginFinish>,
) -> Result<(HeaderMap, Json<Value>)> {
    auth::csrf(&app, &h)?;
    let raw: Option<String> = redis::cmd("GETDEL")
        .arg(format!("passkey-login:{}", hash(&p.challenge_id)))
        .query_async(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    let state: Authentication =
        serde_json::from_str(&raw.ok_or_else(Error::unauthorized)?).map_err(Error::internal)?;
    let result = service(&app)?
        .finish_passkey_authentication(&p.credential, &state.state)
        .map_err(|_| Error::unauthorized())?;
    let mut tx = app.db.begin().await?;
    let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id=$1 AND NOT disabled AND approved AND email_verified)").bind(state.user).fetch_one(&mut *tx).await?;
    if !active {
        return Err(Error::unauthorized());
    }
    let rows: Vec<(Uuid, Value)> =
        sqlx::query_as("SELECT id,credential FROM passkeys WHERE user_id=$1 FOR UPDATE")
            .bind(state.user)
            .fetch_all(&mut *tx)
            .await?;
    let mut matched = false;
    for (id, value) in rows {
        let mut key: Passkey = serde_json::from_value(value).map_err(Error::internal)?;
        if key.cred_id() == result.cred_id() {
            key.update_credential(&result);
            matched = true;
            sqlx::query("UPDATE passkeys SET credential=$1,last_used_at=now() WHERE id=$2")
                .bind(serde_json::to_value(key).map_err(Error::internal)?)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    if !matched {
        return Err(Error::unauthorized());
    }
    tx.commit().await?;
    crate::lifecycle::login_event(&app, state.user, "passkey", true, &h).await;
    auth::session(&app, state.user, &h).await
}
pub async fn remove(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    sqlx::query("DELETE FROM passkeys WHERE id=$1 AND user_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    app.event(u.id, None, "security", "Removed a passkey", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
