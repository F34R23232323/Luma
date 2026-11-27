use crate::{
    auth,
    error::{Error, Result},
    state::{hash, App},
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, SaltString},
    Argon2, PasswordHasher, PasswordVerifier,
};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;
#[derive(Deserialize)]
pub struct NewUser {
    pub name: String,
    pub email: String,
    pub password: String,
    pub role: String,
}
pub async fn create(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<NewUser>,
) -> Result<Json<Value>> {
    let actor = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &actor, "admin:users").await?;
    let role_exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM roles WHERE name=$1)")
        .bind(&p.role)
        .fetch_one(&app.db)
        .await?;
    if p.name.trim().is_empty()
        || p.name.len() > 80
        || !p.email.contains('@')
        || p.email.len() > 254
        || p.password.len() < 12
        || p.password.len() > 128
        || !role_exists
        || (actor.role != "admin" && p.role != "user")
    {
        return Err(Error::bad(
            "Use a valid name, email, role and password of 12–128 characters.",
        ));
    }
    let pass = p.password;
    let password = tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(pass.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|h| h.to_string())
    })
    .await
    .map_err(Error::internal)?
    .map_err(Error::internal)?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO users(id,name,email,password_hash,role) VALUES($1,$2,$3,$4,$5)")
        .bind(id)
        .bind(p.name.trim())
        .bind(p.email.trim().to_lowercase())
        .bind(password)
        .bind(p.role)
        .execute(&app.db)
        .await
        .map_err(|e| {
            if e.as_database_error()
                .is_some_and(|v| v.is_unique_violation())
            {
                Error(
                    StatusCode::CONFLICT,
                    "An account with this email already exists.".into(),
                )
            } else {
                Error::from(e)
            }
        })?;
    app.event(actor.id, None, "admin", &format!("Created account {id}"), 0)
        .await;
    Ok(Json(json!({"id":id})))
}
#[derive(Deserialize)]
pub struct UserPatch {
    pub quota: Option<i64>,
    pub disabled: Option<bool>,
    pub approved: Option<bool>,
    pub role: Option<String>,
    pub bandwidth_limit: Option<i64>,
    pub daily_upload_limit: Option<i32>,
}
pub async fn update(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<UserPatch>,
) -> Result<Json<Value>> {
    let actor = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &actor, "admin:users").await?;
    let target_role: Option<String> = sqlx::query_scalar("SELECT role FROM users WHERE id=$1")
        .bind(id)
        .fetch_optional(&app.db)
        .await?;
    if target_role.is_none() {
        return Err(Error::missing());
    }
    if actor.role != "admin"
        && (target_role.as_deref() != Some("user")
            || p.role.as_deref().is_some_and(|v| v != "user"))
    {
        return Err(Error::bad("Only administrators can manage elevated roles."));
    }
    if actor.id == id
        && (p.approved == Some(false) || p.role.as_ref().is_some_and(|v| v != &actor.role))
    {
        return Err(Error::bad(
            "You cannot remove your own administrative access.",
        ));
    }
    if let Some(ref role) = p.role {
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM roles WHERE name=$1)")
            .bind(role)
            .fetch_one(&app.db)
            .await?;
        if !exists {
            return Err(Error::bad("Unknown role."));
        }
    }
    if actor.id == id && p.disabled.unwrap_or(false) {
        return Err(Error::bad("You cannot suspend your own account."));
    }
    if p.quota
        .is_some_and(|q| !(1024 * 1024..=1024i64.pow(4) * 100).contains(&q))
    {
        return Err(Error::bad("Quota must be between 1 MB and 100 TB."));
    }
    let mut tx = app.db.begin().await?;
    if p.bandwidth_limit
        .is_some_and(|v| !(0..=1024i64.pow(4) * 100).contains(&v))
        || p.daily_upload_limit
            .is_some_and(|v| !(0..=100000).contains(&v))
    {
        return Err(Error::bad("Invalid bandwidth or upload limit."));
    }
    sqlx::query("UPDATE users SET bandwidth_limit=COALESCE($1,bandwidth_limit),daily_upload_limit=COALESCE($2,daily_upload_limit) WHERE id=$3").bind(p.bandwidth_limit).bind(p.daily_upload_limit).bind(id).execute(&mut *tx).await?;
    let r = sqlx::query(
        "UPDATE users SET quota=COALESCE($1,quota),disabled=COALESCE($2,disabled),approved=COALESCE($4,approved),role=COALESCE($5,role) WHERE id=$3",
    )
    .bind(p.quota)
    .bind(p.disabled)
    .bind(id)
    .bind(p.approved)
    .bind(&p.role)
    .execute(&mut *tx)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::missing());
    }
    if p.disabled.unwrap_or(false)
        || p.approved == Some(false)
        || p.role
            .as_ref()
            .is_some_and(|v| Some(v) != target_role.as_ref())
    {
        sqlx::query("DELETE FROM sessions WHERE user_id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    app.event(actor.id, None, "admin", &format!("Updated account {id}"), 0)
        .await;
    Ok(Json(json!({"success":true})))
}
pub fn current_hash(h: &HeaderMap) -> String {
    let raw = h
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.split(';')
                .find_map(|p| p.trim().strip_prefix("luma_session="))
        })
        .unwrap_or("");
    hash(raw)
}
pub async fn sessions(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',token_hash,'current',token_hash=$2,'label',label,'trusted',trusted,'last_used_at',last_used_at,'created_at',created_at,'expires_at',expires_at) FROM sessions WHERE user_id=$1 AND expires_at>now() ORDER BY created_at DESC").bind(u.id).bind(current_hash(&h)).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn revoke_session(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    sqlx::query("DELETE FROM sessions WHERE token_hash=$1 AND user_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    app.event(u.id, None, "session", "Revoked a session", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
#[derive(Deserialize)]
pub struct DevicePatch {
    pub label: String,
    pub trusted: bool,
    pub password: String,
}
pub async fn update_device(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(p): Json<DevicePatch>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    if p.label.trim().is_empty() || p.label.len() > 160 || p.label.chars().any(char::is_control) {
        return Err(Error::bad("Use a device name of 1–160 characters."));
    }
    crate::identity::verify_password(&app, u.id, &p.password).await?;
    let result = sqlx::query("UPDATE sessions SET label=$1,trusted=$2 WHERE user_id=$3 AND token_hash=$4 AND expires_at>now()")
        .bind(p.label.trim()).bind(p.trusted).bind(u.id).bind(id).execute(&app.db).await?;
    if result.rows_affected() == 0 {
        return Err(Error::missing());
    }
    app.event(u.id, None, "session", "Updated a trusted device", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
#[derive(Deserialize)]
pub struct PasswordInput {
    pub current_password: String,
    pub new_password: String,
}
pub async fn password(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<PasswordInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    auth::rate(&app, &format!("password:{}", u.id), 5, 900).await?;
    if p.current_password.len() > 128 || p.new_password.len() < 12 || p.new_password.len() > 128 {
        return Err(Error::bad("Use a new password of 12–128 characters."));
    }
    let old: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id=$1")
        .bind(u.id)
        .fetch_one(&app.db)
        .await?;
    let new = tokio::task::spawn_blocking(move || {
        let old = PasswordHash::new(&old).map_err(|_| ())?;
        Argon2::default()
            .verify_password(p.current_password.as_bytes(), &old)
            .map_err(|_| ())?;
        Argon2::default()
            .hash_password(p.new_password.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|h| h.to_string())
            .map_err(|_| ())
    })
    .await
    .map_err(Error::internal)?
    .map_err(|_| {
        Error(
            StatusCode::FORBIDDEN,
            "Current password is incorrect.".into(),
        )
    })?;
    let mut tx = app.db.begin().await?;
    sqlx::query("UPDATE users SET password_hash=$1 WHERE id=$2")
        .bind(new)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1 AND token_hash<>$2")
        .bind(u.id)
        .bind(current_hash(&h))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.event(
        u.id,
        None,
        "account",
        "Changed password and revoked other sessions",
        0,
    )
    .await;
    Ok(Json(json!({"success":true})))
}
