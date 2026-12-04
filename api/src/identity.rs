use crate::{
    auth,
    error::{Error, Result},
    state::{hash, token, App},
};
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, SaltString},
    Argon2, PasswordHasher, PasswordVerifier,
};
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    Json,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

pub const PERMISSIONS: &[&str] = &[
    "library",
    "upload",
    "share",
    "moderate",
    "admin:users",
    "admin:settings",
    "admin:roles",
    "admin:storage",
    "admin:jobs",
    "admin:logs",
    "admin:domains",
    "admin:analytics",
];
pub const SCOPES: &[&str] = &[
    "images:read",
    "images:write",
    "images:delete",
    "upload",
    "folders:read",
    "folders:write",
    "collections:read",
    "collections:write",
    "albums:read",
    "albums:write",
    "shares:read",
    "shares:write",
    "profiles:read",
    "profiles:write",
    "stats:read",
    "webhooks:read",
    "webhooks:write",
    "requests:read",
    "requests:write",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub default_uploads: crate::uploads::Options,
    pub registration: String,
    pub email_verification: bool,
    pub username_login: bool,
    pub trash_days: i32,
    pub max_folder_depth: i32,
    pub announcements: Vec<String>,
    pub maintenance: bool,
    pub comments: bool,
    pub explore: bool,
    pub guest_uploads: bool,
    pub upload_requests: bool,
    pub guest_owner: Option<Uuid>,
    pub guest_max_bytes: i64,
    pub guest_daily_limit: i32,
    pub ocr: bool,
    pub perceptual_hashing: bool,
    pub analytics: bool,
    pub analytics_geo: bool,
    pub analytics_referrers: bool,
    pub max_upload_bytes: i64,
    pub uploads_per_minute: i64,
    pub api_requests_per_minute: i64,
    pub daily_upload_limit: i32,
    pub monthly_bandwidth_limit: i64,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            default_uploads: crate::uploads::Options::default(),
            registration: "disabled".into(),
            email_verification: true,
            username_login: true,
            trash_days: 30,
            max_folder_depth: 32,
            announcements: vec![],
            maintenance: false,
            comments: false,
            explore: false,
            guest_uploads: false,
            upload_requests: true,
            guest_owner: None,
            guest_max_bytes: 5 * 1024 * 1024,
            guest_daily_limit: 100,
            ocr: false,
            perceptual_hashing: true,
            analytics: true,
            analytics_geo: false,
            analytics_referrers: true,
            max_upload_bytes: 0,
            uploads_per_minute: 60,
            api_requests_per_minute: 600,
            daily_upload_limit: 0,
            monthly_bandwidth_limit: 0,
        }
    }
}
impl Policy {
    pub async fn load(app: &App) -> Result<Self> {
        let value: Value = sqlx::query_scalar("SELECT value FROM instance_settings WHERE id=true")
            .fetch_one(&app.db)
            .await?;
        serde_json::from_value(value).map_err(Error::internal)
    }
}
pub fn mail_available() -> bool {
    std::env::var("MAIL_MODE").ok().as_deref() == Some("file")
        || (std::env::var("SMTP_HOST").is_ok() && std::env::var("SMTP_FROM").is_ok())
}
pub fn seal(app: &App, text: &str) -> Result<String> {
    let cipher = Aes256Gcm::new_from_slice(&app.auth_key)
        .map_err(|_| Error::bad("Invalid encryption key"))?;
    let mut nonce = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce);
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce), text.as_bytes())
        .map_err(|_| Error::internal("Secret encryption failed"))?;
    Ok(URL_SAFE_NO_PAD.encode([nonce.as_slice(), encrypted.as_slice()].concat()))
}
pub fn unseal(app: &App, text: &str) -> Result<String> {
    let data = URL_SAFE_NO_PAD.decode(text).map_err(Error::internal)?;
    if data.len() < 28 {
        return Err(Error::internal("Invalid encrypted record"));
    }
    let cipher = Aes256Gcm::new_from_slice(&app.auth_key)
        .map_err(|_| Error::internal("Invalid encryption key"))?;
    String::from_utf8(
        cipher
            .decrypt(Nonce::from_slice(&data[..12]), &data[12..])
            .map_err(|_| Error::internal("Unable to decrypt secret; check auth-key backup"))?,
    )
    .map_err(Error::internal)
}
pub async fn password_hash(pass: String) -> Result<String> {
    if !(12..=128).contains(&pass.len()) {
        return Err(Error::bad("Use a password of 12–128 characters."));
    }
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(pass.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|v| v.to_string())
    })
    .await
    .map_err(Error::internal)?
    .map_err(Error::internal)
}
pub async fn verify_password(app: &App, id: Uuid, pass: &str) -> Result<()> {
    auth::rate(app, &format!("reauth:{id}"), 10, 900).await?;
    let ph: String = sqlx::query_scalar(
        "SELECT password_hash FROM users WHERE id=$1 AND NOT disabled AND approved",
    )
    .bind(id)
    .fetch_optional(&app.db)
    .await?
    .ok_or_else(Error::unauthorized)?;
    let pass = pass.to_owned();
    let valid = tokio::task::spawn_blocking(move || {
        pass.len() <= 128
            && PasswordHash::new(&ph).is_ok_and(|p| {
                Argon2::default()
                    .verify_password(pass.as_bytes(), &p)
                    .is_ok()
            })
    })
    .await
    .map_err(Error::internal)?;
    if !valid {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Current password is incorrect.".into(),
        ));
    }
    Ok(())
}
pub async fn permission(_app: &App, u: &auth::User, permission: &str) -> Result<()> {
    let allowed = u.permissions.iter().any(|v| v == "*" || v == permission);
    if allowed {
        Ok(())
    } else {
        Err(Error(
            StatusCode::FORBIDDEN,
            "Your role does not allow this action.".into(),
        ))
    }
}
pub fn bearer(h: &HeaderMap) -> Option<&str> {
    h.get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|v| v.starts_with("luma_pat_"))
}
pub async fn token_user(app: &App, raw: &str) -> Result<auth::User> {
    sqlx::query_as::<_,auth::User>("SELECT u.id,u.name,u.email,u.role,u.quota,u.settings,u.avatar_image,(SELECT permissions FROM roles WHERE name=u.role) AS permissions FROM users u JOIN api_tokens t ON t.user_id=u.id WHERE t.token_hash=$1 AND t.revoked_at IS NULL AND (t.expires_at IS NULL OR t.expires_at>now()) AND NOT u.disabled AND u.approved AND u.email_verified").bind(hash(raw)).fetch_optional(&app.db).await?.ok_or_else(Error::unauthorized)
}
pub async fn token_guard(
    State(app): State<App>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Result<axum::response::Response> {
    let path = req.uri().path();
    let resource_permission = if path.starts_with("/api/v1/images")
        || path.starts_with("/api/v1/folders")
        || path.starts_with("/api/v1/collections")
        || path == "/api/v1/trash"
        || path == "/api/v1/stats"
        || path.starts_with("/api/v1/searches")
        || path.starts_with("/api/v1/tags")
        || path.starts_with("/api/v1/webhooks")
    {
        Some("library")
    } else if path.starts_with("/api/v1/shares")
        || path.starts_with("/api/v1/albums")
        || path.starts_with("/api/v1/requests")
    {
        Some("share")
    } else if path.starts_with("/api/v1/profiles")
        || path.starts_with("/api/v1/uploads")
        || path == "/api/v1/domains"
    {
        Some("upload")
    } else {
        None
    };
    if let Some(permission_name) = resource_permission {
        let u = auth::user(&app, req.headers()).await?;
        permission(&app, &u, permission_name).await?;
    }
    if let Some(raw) = bearer(req.headers()) {
        let row:Option<(Uuid,Vec<String>,i32)>=sqlx::query_as("SELECT id,scopes,rate_limit FROM api_tokens WHERE token_hash=$1 AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>now())").bind(hash(raw)).fetch_optional(&app.db).await?;
        let (id, scopes, limit) = row.ok_or_else(Error::unauthorized)?;
        let method = req.method().as_str();
        let read = method == "GET" || method == "HEAD";
        let needed = if path.starts_with("/api/v1/files") {
            if path.ends_with("/share") {
                "shares:write".to_owned()
            } else if read {
                "images:read".to_owned()
            } else if method == "DELETE" {
                "images:delete".to_owned()
            } else {
                "upload".to_owned()
            }
        } else if path == "/api/v1/upload" || path.starts_with("/api/v1/uploads") {
            "upload".to_owned()
        } else if path == "/api/v1/analytics" && read {
            "stats:read".into()
        } else if path == "/api/v1/domains" && read {
            "profiles:read".into()
        } else if path.starts_with("/api/v1/searches") || path.starts_with("/api/v1/tags") {
            if read {
                "images:read".into()
            } else {
                "images:write".into()
            }
        } else if ["/i/", "/t/", "/img/", "/media/", "/r/", "/s/"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
        {
            "images:read".into()
        } else if let Some(area) = path
            .strip_prefix("/api/v1/")
            .and_then(|p| p.split('/').next())
            .filter(|v| {
                [
                    "images",
                    "folders",
                    "collections",
                    "shares",
                    "albums",
                    "profiles",
                    "stats",
                    "webhooks",
                    "requests",
                ]
                .contains(v)
            })
        {
            format!(
                "{area}:{}",
                if read {
                    "read"
                } else if area == "images" && method == "DELETE" {
                    "delete"
                } else {
                    "write"
                }
            )
        } else {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "API tokens cannot manage accounts or administration.".into(),
            ));
        };
        if !scopes.contains(&needed) {
            return Err(Error(
                StatusCode::FORBIDDEN,
                format!("This token requires the {needed} scope."),
            ));
        }
        let u = token_user(&app, raw).await?;
        permission(
            &app,
            &u,
            if needed == "upload" || needed.starts_with("profiles:") {
                "upload"
            } else if needed.starts_with("shares:") || needed.starts_with("albums:") {
                "share"
            } else {
                "library"
            },
        )
        .await?;
        auth::rate(&app, &format!("api-token:{id}"), i64::from(limit), 60).await?;
        sqlx::query("UPDATE api_tokens SET last_used_at=now() WHERE id=$1")
            .bind(id)
            .execute(&app.db)
            .await?;
    }
    Ok(next.run(req).await)
}
pub async fn tokens(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'name',name,'scopes',scopes,'rate_limit',rate_limit,'expires_at',expires_at,'revoked_at',revoked_at,'last_used_at',last_used_at,'created_at',created_at) FROM api_tokens WHERE user_id=$1 ORDER BY created_at DESC").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!({"tokens":rows,"scopes":SCOPES})))
}
#[derive(Deserialize)]
pub struct TokenInput {
    pub name: String,
    pub scopes: Vec<String>,
    pub expires_days: i32,
    pub rate_limit: i32,
    pub password: String,
}
pub async fn create_token(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<TokenInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    verify_password(&app, u.id, &p.password).await?;
    if p.name.trim().is_empty()
        || p.name.len() > 80
        || p.scopes.is_empty()
        || p.scopes.len() > SCOPES.len()
        || p.scopes.iter().any(|s| !SCOPES.contains(&s.as_str()))
        || !(1..=365).contains(&p.expires_days)
        || !(1..=1000).contains(&p.rate_limit)
    {
        return Err(Error::bad(
            "Choose a name, valid scopes, 1–365 days and 1–1,000 requests per minute.",
        ));
    }
    let id = Uuid::new_v4();
    let raw = format!("luma_pat_{}", token());
    sqlx::query("INSERT INTO api_tokens(id,user_id,name,token_hash,scopes,rate_limit,expires_at) VALUES($1,$2,$3,$4,$5,$6,now()+$7*interval '1 day')").bind(id).bind(u.id).bind(p.name.trim()).bind(hash(&raw)).bind(p.scopes).bind(p.rate_limit).bind(p.expires_days).execute(&app.db).await?;
    app.event(u.id, None, "security", "Created a scoped API token", 0)
        .await;
    Ok(Json(json!({"id":id,"token":raw})))
}
pub async fn revoke_token(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    sqlx::query("UPDATE api_tokens SET revoked_at=now() WHERE id=$1 AND user_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    app.event(u.id, None, "security", "Revoked an API token", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
pub async fn get_policy(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    permission(&app, &u, "admin:settings").await?;
    Ok(Json(
        json!({"policy":Policy::load(&app).await?,"mail_available":mail_available(),"source":"database","restart_required":false}),
    ))
}
pub async fn save_policy(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Policy>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    permission(&app, &u, "admin:settings").await?;
    if !["disabled", "public", "invitation", "approval"].contains(&p.registration.as_str())
        || !(1..=365).contains(&p.trash_days)
        || !(1..=100).contains(&p.max_folder_depth)
        || p.announcements.len() > 10
        || p.announcements.iter().any(|v| v.len() > 1000)
        || !(0..=app.config.uploads.max_file_bytes).contains(&p.max_upload_bytes)
        || !(1..=1000).contains(&p.uploads_per_minute)
        || !(0..=10000).contains(&p.api_requests_per_minute)
        || !(0..=100000).contains(&p.daily_upload_limit)
        || !(0..=1024i64.pow(4) * 100).contains(&p.monthly_bandwidth_limit)
        || !(1..=20 * 1024 * 1024).contains(&p.guest_max_bytes)
        || !(1..=10000).contains(&p.guest_daily_limit)
    {
        return Err(Error::bad("Invalid instance policy."));
    }
    if p.guest_uploads {
        let owner = p
            .guest_owner
            .ok_or_else(|| Error::bad("Choose the account that receives guest uploads."))?;
        let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users u JOIN roles r ON r.name=u.role WHERE u.id=$1 AND NOT u.disabled AND u.approved AND u.email_verified AND ('*'=ANY(r.permissions) OR 'upload'=ANY(r.permissions)))").bind(owner).fetch_one(&app.db).await?;
        if !valid {
            return Err(Error::bad(
                "The guest destination account must be active and permitted to upload.",
            ));
        }
    }
    if p.registration != "disabled" && p.email_verification && !mail_available() {
        return Err(Error::bad(
            "Configure SMTP before enabling email-verified registration.",
        ));
    }
    if p.default_uploads.folder.is_some()
        || p.default_uploads.collection.is_some()
        || !p.default_uploads.relative_path.is_empty()
    {
        return Err(Error::bad(
            "Instance upload defaults cannot reference personal destinations.",
        ));
    }
    p.default_uploads.validate(&app, u.id).await?;
    let previous = Policy::load(&app).await?;
    sqlx::query("UPDATE instance_settings SET value=$1,updated_at=now() WHERE id=true")
        .bind(serde_json::to_value(&p).map_err(Error::internal)?)
        .execute(&app.db)
        .await?;
    app.analytics.update(&p);
    if p.ocr && !previous.ocr {
        sqlx::query("INSERT INTO jobs(image_id,kind) SELECT i.id,'ocr' FROM images i WHERE i.frames=1 AND i.deleted_at IS NULL AND NOT i.metadata_removed AND i.ocr_text='' AND NOT EXISTS(SELECT 1 FROM jobs j WHERE j.image_id=i.id AND j.kind='ocr' AND j.status IN('pending','running'))").execute(&app.db).await?;
    }
    if p.perceptual_hashing && !previous.perceptual_hashing {
        sqlx::query("INSERT INTO jobs(image_id,kind) SELECT i.id,'metadata' FROM images i WHERE i.perceptual_hash IS NULL AND i.deleted_at IS NULL AND NOT i.metadata_removed AND NOT EXISTS(SELECT 1 FROM jobs j WHERE j.image_id=i.id AND j.kind='metadata' AND j.status IN('pending','running'))").execute(&app.db).await?;
    }
    app.event(u.id, None, "admin", "Updated instance policy", 0)
        .await;
    Ok(Json(json!(p)))
}

pub async fn roles(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    if !u
        .permissions
        .iter()
        .any(|v| v == "*" || v == "admin:users" || v == "admin:roles")
    {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Your role does not allow role management.".into(),
        ));
    }
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('name',name,'permissions',permissions,'builtin',builtin,'users',(SELECT count(*) FROM users WHERE role=roles.name)) FROM roles ORDER BY builtin DESC,name").fetch_all(&app.db).await?;
    Ok(Json(json!({"roles":rows,"permissions":PERMISSIONS})))
}
#[derive(Deserialize)]
pub struct RoleInput {
    pub name: String,
    pub permissions: Vec<String>,
}
pub async fn save_role(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<RoleInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    permission(&app, &u, "admin:roles").await?;
    if !(3..=40).contains(&p.name.len())
        || !p
            .name
            .bytes()
            .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'-')
        || p.permissions.len() > PERMISSIONS.len()
        || p.permissions
            .iter()
            .any(|v| !PERMISSIONS.contains(&v.as_str()))
    {
        return Err(Error::bad(
            "Use a lowercase role name and known permissions.",
        ));
    }
    for v in &p.permissions {
        permission(&app, &u, v).await?;
    }
    let changed=sqlx::query("INSERT INTO roles(name,permissions) VALUES($1,$2) ON CONFLICT(name) DO UPDATE SET permissions=EXCLUDED.permissions WHERE NOT roles.builtin").bind(&p.name).bind(p.permissions).execute(&app.db).await?;
    if changed.rows_affected() == 0 {
        return Err(Error::bad("Built-in roles cannot be changed."));
    }
    app.event(u.id, None, "admin", &format!("Saved role {}", p.name), 0)
        .await;
    Ok(Json(json!({"success":true})))
}
pub async fn delete_role(
    State(app): State<App>,
    h: HeaderMap,
    Path(name): Path<String>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    permission(&app, &u, "admin:roles").await?;
    let assigned:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE role=$1) OR EXISTS(SELECT 1 FROM invitations WHERE role=$1)").bind(&name).fetch_one(&app.db).await?;
    if assigned {
        return Err(Error::bad(
            "Reassign accounts and remove invitations before deleting this role.",
        ));
    }
    let changed = sqlx::query("DELETE FROM roles WHERE name=$1 AND NOT builtin")
        .bind(&name)
        .execute(&app.db)
        .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::bad("Built-in roles cannot be deleted."));
    }
    app.event(u.id, None, "admin", &format!("Deleted role {name}"), 0)
        .await;
    Ok(Json(json!({"success":true})))
}
