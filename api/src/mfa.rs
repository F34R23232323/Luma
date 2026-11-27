use crate::{
    auth,
    error::{Error, Result},
    identity,
    state::{hash, token, App},
};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use totp_rs::{Algorithm, Secret, TOTP};
use uuid::Uuid;

fn generator(app: &App, secret: Vec<u8>, email: &str) -> Result<TOTP> {
    TOTP::new(
        Algorithm::SHA1,
        6,
        0,
        30,
        secret,
        Some(app.config.branding.name.clone()),
        email.into(),
    )
    .map_err(Error::internal)
}
pub async fn verify(app: &App, id: Uuid, code: &str) -> Result<()> {
    auth::rate(app, &format!("mfa:{id}"), 10, 300).await?;
    let mut tx = app.db.begin().await?;
    let row:Option<(Option<String>,i64)>=sqlx::query_as("SELECT totp_secret,totp_last_step FROM users WHERE id=$1 AND NOT disabled AND approved AND email_verified FOR UPDATE").bind(id).fetch_optional(&mut *tx).await?;
    let (secret, last) = row.ok_or_else(Error::unauthorized)?;
    let Some(secret) = secret else { return Ok(()) };
    let clean = code.trim().replace([' ', '-'], "");
    if clean.len() == 6 && clean.bytes().all(|v| v.is_ascii_digit()) {
        let bytes = hex::decode(identity::unseal(app, &secret)?).map_err(Error::internal)?;
        let totp = generator(app, bytes, "account")?;
        let step = chrono::Utc::now().timestamp() / 30;
        for candidate in [step, step - 1, step + 1] {
            if candidate > last && totp.check(&clean, (candidate * 30) as u64) {
                sqlx::query("UPDATE users SET totp_last_step=$1 WHERE id=$2")
                    .bind(candidate)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                return Ok(());
            }
        }
    } else if clean.len() == 16 {
        let used = sqlx::query("DELETE FROM recovery_codes WHERE user_id=$1 AND code_hash=$2")
            .bind(id)
            .bind(hash(clean.to_lowercase()))
            .execute(&mut *tx)
            .await?;
        if used.rows_affected() == 1 {
            tx.commit().await?;
            return Ok(());
        }
    }
    Err(Error(
        StatusCode::UNAUTHORIZED,
        "The authentication code is invalid or has already been used.".into(),
    ))
}
pub async fn status(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let enabled: bool = sqlx::query_scalar("SELECT totp_secret IS NOT NULL FROM users WHERE id=$1")
        .bind(u.id)
        .fetch_one(&app.db)
        .await?;
    let codes: i64 = sqlx::query_scalar("SELECT count(*) FROM recovery_codes WHERE user_id=$1")
        .bind(u.id)
        .fetch_one(&app.db)
        .await?;
    Ok(Json(
        json!({"enabled":enabled,"recovery_codes_remaining":codes}),
    ))
}
#[derive(Deserialize)]
pub struct Password {
    pub password: String,
}
pub async fn begin(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Password>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::verify_password(&app, u.id, &p.password).await?;
    let enabled: bool = sqlx::query_scalar("SELECT totp_secret IS NOT NULL FROM users WHERE id=$1")
        .bind(u.id)
        .fetch_one(&app.db)
        .await?;
    if enabled {
        return Err(Error::bad("Two-factor authentication is already enabled."));
    }
    let bytes = Secret::generate_secret()
        .to_bytes()
        .map_err(Error::internal)?;
    let totp = generator(&app, bytes.clone(), &u.email)?;
    let secret = identity::seal(&app, &hex::encode(bytes))?;
    redis::cmd("SET")
        .arg(format!("mfa-enroll:{}", u.id))
        .arg(secret)
        .arg("EX")
        .arg(600)
        .query_async::<()>(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    Ok(Json(
        json!({"secret":totp.get_secret_base32(),"uri":totp.get_url()}),
    ))
}
#[derive(Deserialize)]
pub struct Code {
    pub code: String,
}
async fn codes(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, id: Uuid) -> Result<Vec<String>> {
    sqlx::query("DELETE FROM recovery_codes WHERE user_id=$1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    let mut codes = vec![];
    for _ in 0..10 {
        let raw = token()[..16].to_owned();
        sqlx::query("INSERT INTO recovery_codes(user_id,code_hash) VALUES($1,$2)")
            .bind(id)
            .bind(hash(&raw))
            .execute(&mut **tx)
            .await?;
        codes.push(format!(
            "{}-{}-{}-{}",
            &raw[..4],
            &raw[4..8],
            &raw[8..12],
            &raw[12..]
        ));
    }
    Ok(codes)
}
pub async fn finish(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Code>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    auth::rate(&app, &format!("mfa-confirm:{}", u.id), 10, 300).await?;
    let secret: Option<String> = redis::cmd("GET")
        .arg(format!("mfa-enroll:{}", u.id))
        .query_async(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    let secret = secret.ok_or_else(|| Error::bad("Enrollment expired. Start again."))?;
    let totp = generator(
        &app,
        hex::decode(identity::unseal(&app, &secret)?).map_err(Error::internal)?,
        &u.email,
    )?;
    let step = chrono::Utc::now().timestamp() / 30;
    let accepted = [step, step - 1, step + 1]
        .into_iter()
        .find(|v| totp.check(p.code.trim(), (*v * 30) as u64));
    if accepted.is_none() {
        return Err(Error::bad("The authentication code is incorrect."));
    }
    let mut tx = app.db.begin().await?;
    let changed = sqlx::query(
        "UPDATE users SET totp_secret=$1,totp_last_step=$2 WHERE id=$3 AND totp_secret IS NULL",
    )
    .bind(secret)
    .bind(accepted.unwrap())
    .bind(u.id)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() != 1 {
        return Err(Error::bad("Two-factor authentication is already enabled."));
    }
    let recovery = codes(&mut tx, u.id).await?;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1 AND token_hash<>$2")
        .bind(u.id)
        .bind(crate::accounts::current_hash(&h))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    redis::cmd("DEL")
        .arg(format!("mfa-enroll:{}", u.id))
        .query_async::<i64>(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    app.event(
        u.id,
        None,
        "security",
        "Enabled two-factor authentication",
        0,
    )
    .await;
    Ok(Json(json!({"success":true,"recovery_codes":recovery})))
}
#[derive(Deserialize)]
pub struct Disable {
    pub password: String,
    pub code: String,
}
pub async fn disable(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Disable>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::verify_password(&app, u.id, &p.password).await?;
    verify(&app, u.id, &p.code).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("UPDATE users SET totp_secret=NULL,totp_last_step=-1 WHERE id=$1")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM recovery_codes WHERE user_id=$1")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.event(
        u.id,
        None,
        "security",
        "Disabled two-factor authentication",
        0,
    )
    .await;
    Ok(Json(json!({"success":true})))
}
pub async fn regenerate(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Disable>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::verify_password(&app, u.id, &p.password).await?;
    verify(&app, u.id, &p.code).await?;
    let enabled: bool = sqlx::query_scalar("SELECT totp_secret IS NOT NULL FROM users WHERE id=$1")
        .bind(u.id)
        .fetch_one(&app.db)
        .await?;
    if !enabled {
        return Err(Error::bad("Enable two-factor authentication first."));
    }
    let mut tx = app.db.begin().await?;
    let recovery = codes(&mut tx, u.id).await?;
    tx.commit().await?;
    app.event(u.id, None, "security", "Regenerated recovery codes", 0)
        .await;
    Ok(Json(json!({"recovery_codes":recovery})))
}
#[derive(Deserialize)]
pub struct Challenge {
    pub challenge: String,
    pub code: String,
}
pub async fn login(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Challenge>,
) -> Result<(HeaderMap, Json<Value>)> {
    auth::csrf(&app, &h)?;
    let key = format!("mfa-login:{}", hash(&p.challenge));
    let id: Option<String> = redis::cmd("GET")
        .arg(&key)
        .query_async(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    let id =
        Uuid::parse_str(&id.ok_or_else(Error::unauthorized)?).map_err(|_| Error::unauthorized())?;
    verify(&app, id, &p.code).await?;
    let consumed: i64 = redis::cmd("DEL")
        .arg(&key)
        .query_async(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    if consumed != 1 {
        return Err(Error::unauthorized());
    }
    crate::lifecycle::login_event(&app, id, "two-factor", true, &h).await;
    auth::session(&app, id, &h).await
}
