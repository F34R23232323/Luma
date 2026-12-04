use crate::{
    auth,
    error::{Error, Result},
    identity::{self, Policy},
    state::{hash, token, App},
};
use axum::{
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::SocketAddr;
use uuid::Uuid;

pub async fn login_event(app: &App, id: Uuid, method: &str, success: bool, h: &HeaderMap) {
    let agent: String = h
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("API client")
        .chars()
        .take(180)
        .collect();
    let _ =
        sqlx::query("INSERT INTO login_history(user_id,method,success,agent) VALUES($1,$2,$3,$4)")
            .bind(id)
            .bind(method)
            .bind(success)
            .bind(agent)
            .execute(&app.db)
            .await;
    if success {
        app.event(id, None, "login", &format!("Signed in with {method}"), 0)
            .await;
    }
}
#[derive(Serialize, Deserialize)]
struct Mail {
    to: String,
    subject: String,
    body: String,
}
async fn queue_mail(app: &App, to: &str, subject: &str, body: String) -> Result<()> {
    if !identity::mail_available() {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Email delivery is not configured on this server.".into(),
        ));
    }
    let mail = Mail {
        to: to.into(),
        subject: subject.into(),
        body,
    };
    let encrypted = identity::seal(app, &serde_json::to_string(&mail).map_err(Error::internal)?)?;
    sqlx::query("INSERT INTO mail_jobs(id,encrypted_message) VALUES($1,$2)")
        .bind(Uuid::new_v4())
        .bind(encrypted)
        .execute(&app.db)
        .await?;
    Ok(())
}
async fn action_mail(app: &App, id: Uuid, email: &str, kind: &str) -> Result<()> {
    let raw = token();
    sqlx::query("DELETE FROM account_actions WHERE user_id=$1 AND kind=$2")
        .bind(id)
        .bind(kind)
        .execute(&app.db)
        .await?;
    sqlx::query("INSERT INTO account_actions(token_hash,user_id,kind,expires_at) VALUES($1,$2,$3,now()+interval '30 minutes')").bind(hash(&raw)).bind(id).bind(kind).execute(&app.db).await?;
    let action = if kind == "verify" {
        "Verify your email"
    } else {
        "Reset your password"
    };
    // Fragment tokens are not sent in HTTP requests/referrers and are removed by the browser flow.
    queue_mail(app,email,&format!("{action} · {}",app.config.branding.name),format!("{action}\n\nOpen {} /account/{kind}#token={raw}\n\nThis link expires in 30 minutes. If you did not request it, ignore this message.",app.public_url).replace(" /account/","/account/")).await
}
pub async fn deliver_mail(app: &App) -> Result<()> {
    let row:Option<(Uuid,String)>=sqlx::query_as("UPDATE mail_jobs SET status='sending',attempts=attempts+1,available_at=now()+interval '5 minutes' WHERE id=(SELECT id FROM mail_jobs WHERE (status='pending' OR status='sending') AND attempts<5 AND available_at<=now() ORDER BY created_at FOR UPDATE SKIP LOCKED LIMIT 1) RETURNING id,encrypted_message").fetch_optional(&app.db).await?;
    let Some((id, encrypted)) = row else {
        return Ok(());
    };
    let mail: Mail =
        serde_json::from_str(&identity::unseal(app, &encrypted)?).map_err(Error::internal)?;
    let result: Result<()> = async {
        if std::env::var("MAIL_MODE").ok().as_deref() == Some("file") {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let dir = app.data.join("mail");
            tokio::fs::create_dir_all(&dir).await?;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(dir.join(format!("{id}.json")))?;
            file.write_all(
                serde_json::to_string(&mail)
                    .map_err(Error::internal)?
                    .as_bytes(),
            )?;
            return Ok(());
        }
        use lettre::{
            transport::smtp::authentication::Credentials, AsyncSmtpTransport, AsyncTransport,
            Message, Tokio1Executor,
        };
        let host = std::env::var("SMTP_HOST").map_err(Error::internal)?;
        let from = std::env::var("SMTP_FROM").map_err(Error::internal)?;
        let message = Message::builder()
            .from(from.parse().map_err(Error::internal)?)
            .to(mail.to.parse().map_err(Error::internal)?)
            .subject(mail.subject)
            .body(mail.body)
            .map_err(Error::internal)?;
        let mut builder =
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host).map_err(Error::internal)?;
        if let Ok(port) = std::env::var("SMTP_PORT") {
            builder = builder.port(port.parse().map_err(Error::internal)?);
        }
        if let Ok(user) = std::env::var("SMTP_USER") {
            builder = builder.credentials(Credentials::new(
                user,
                std::env::var("SMTP_PASSWORD").map_err(Error::internal)?,
            ));
        }
        builder
            .timeout(Some(std::time::Duration::from_secs(15)))
            .build()
            .send(message)
            .await
            .map_err(Error::internal)?;
        Ok(())
    }
    .await;
    if result.is_ok() {
        sqlx::query("DELETE FROM mail_jobs WHERE id=$1")
            .bind(id)
            .execute(&app.db)
            .await?;
    } else {
        sqlx::query("UPDATE mail_jobs SET status=CASE WHEN attempts>=5 THEN 'failed' ELSE 'pending' END,available_at=now()+interval '1 minute' WHERE id=$1").bind(id).execute(&app.db).await?;
        tracing::warn!(job=%id,"Email delivery failed; retry scheduled without logging private message contents");
    }
    Ok(())
}
#[derive(Deserialize)]
pub struct Registration {
    pub name: String,
    pub email: String,
    pub password: String,
    pub username: Option<String>,
    pub invitation: Option<String>,
}
fn valid_email(s: &str) -> bool {
    s.len() <= 254
        && s.contains('@')
        && !s.chars().any(char::is_whitespace)
        && !s.contains(['\r', '\n'])
}
pub fn valid_username(s: &str) -> bool {
    (3..=32).contains(&s.len())
        && s.bytes()
            .all(|v| v.is_ascii_alphanumeric() || v == b'_' || v == b'-')
}
pub async fn register(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(p): Json<Registration>,
) -> Result<Json<Value>> {
    auth::csrf(&app, &h)?;
    auth::rate(&app, &format!("register:{}", peer.ip()), 10, 3600).await?;
    let policy = Policy::load(&app).await?;
    if policy.registration == "disabled" {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Registration is disabled.".into(),
        ));
    }
    let email = p.email.trim().to_lowercase();
    if !valid_email(&email)
        || p.name.trim().is_empty()
        || p.name.len() > 80
        || p.username.as_ref().is_some_and(|v| !valid_username(v))
    {
        return Err(Error::bad("Provide a valid email, name and optional username (3–32 letters, numbers, underscores or hyphens)."));
    }
    if policy.email_verification && !identity::mail_available() {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Registration is temporarily unavailable.".into(),
        ));
    }
    let password = identity::password_hash(p.password).await?;
    let mut tx = app.db.begin().await?;
    let mut role = "user".to_owned();
    let mut invited = false;
    if let Some(invite) = p.invitation.filter(|v| !v.is_empty()) {
        let row:Option<(Uuid,String)>=sqlx::query_as("SELECT id,role FROM invitations WHERE token_hash=$1 AND email=$2 AND used_at IS NULL AND expires_at>now() FOR UPDATE").bind(hash(invite)).bind(&email).fetch_optional(&mut *tx).await?;
        let (id, r) = row.ok_or_else(|| {
            Error::bad("The invitation is invalid, expired or belongs to another email.")
        })?;
        role = r;
        invited = true;
        sqlx::query("UPDATE invitations SET used_at=now() WHERE id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    if policy.registration == "invitation" && !invited {
        return Err(Error::bad("A valid invitation is required."));
    }
    let id = Uuid::new_v4();
    let verified = !policy.email_verification;
    let approved = policy.registration != "approval" || invited;
    sqlx::query("INSERT INTO users(id,name,email,password_hash,role,username,email_verified,approved) VALUES($1,$2,$3,$4,$5,$6,$7,$8)").bind(id).bind(p.name.trim()).bind(&email).bind(password).bind(role).bind(p.username.map(|v|v.to_lowercase())).bind(verified).bind(approved).execute(&mut *tx).await.map_err(|e|if e.as_database_error().is_some_and(|v|v.is_unique_violation()){Error::bad("That email or username cannot be registered.")}else{Error::from(e)})?;
    tx.commit().await?;
    if !verified {
        action_mail(&app, id, &email, "verify").await?;
    }
    app.event(id, None, "account", "Registered account", 0)
        .await;
    Ok(Json(
        json!({"success":true,"email_verification_required":!verified,"approval_required":!approved}),
    ))
}
#[derive(Deserialize)]
pub struct EmailInput {
    pub email: String,
}
pub async fn request_reset(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(p): Json<EmailInput>,
) -> Result<Json<Value>> {
    request_action(&app, &h, peer, &p.email, "reset").await
}
pub async fn request_verification(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(p): Json<EmailInput>,
) -> Result<Json<Value>> {
    request_action(&app, &h, peer, &p.email, "verify").await
}
async fn request_action(
    app: &App,
    h: &HeaderMap,
    peer: SocketAddr,
    email: &str,
    kind: &str,
) -> Result<Json<Value>> {
    auth::csrf(app, h)?;
    auth::rate(app, &format!("email-action:{}", peer.ip()), 30, 3600).await?;
    auth::rate(
        app,
        &format!("email-action:{}", hash(email.trim().to_lowercase())),
        3,
        900,
    )
    .await?;
    if !identity::mail_available() {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Email delivery is not configured.".into(),
        ));
    }
    let row: Option<(Uuid, bool)> =
        sqlx::query_as("SELECT id,email_verified FROM users WHERE email=$1 AND NOT disabled")
            .bind(email.trim().to_lowercase())
            .fetch_optional(&app.db)
            .await?;
    if let Some((id, verified)) = row {
        if kind == "reset" || !verified {
            action_mail(app, id, &email.trim().to_lowercase(), kind).await?;
        }
    }
    Ok(Json(
        json!({"success":true,"message":"If this account is eligible, an email will arrive shortly."}),
    ))
}
#[derive(Deserialize)]
pub struct ActionInput {
    pub token: String,
    pub password: Option<String>,
}
pub async fn verify_email(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<ActionInput>,
) -> Result<Json<Value>> {
    auth::csrf(&app, &h)?;
    let mut tx = app.db.begin().await?;
    let id:Option<Uuid>=sqlx::query_scalar("DELETE FROM account_actions WHERE token_hash=$1 AND kind='verify' AND expires_at>now() RETURNING user_id").bind(hash(p.token)).fetch_optional(&mut *tx).await?;
    let id =
        id.ok_or_else(|| Error::bad("This verification link has expired or was already used."))?;
    sqlx::query("UPDATE users SET email_verified=true WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.event(id, None, "account", "Verified email address", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
pub async fn reset_password(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(p): Json<ActionInput>,
) -> Result<Json<Value>> {
    auth::csrf(&app, &h)?;
    auth::rate(&app, &format!("reset-password:{}", peer.ip()), 10, 900).await?;
    if p.token.len() != 64 {
        return Err(Error::bad("This reset link is invalid."));
    }
    let password = identity::password_hash(p.password.unwrap_or_default()).await?;
    let mut tx = app.db.begin().await?;
    let id:Option<Uuid>=sqlx::query_scalar("DELETE FROM account_actions WHERE token_hash=$1 AND kind='reset' AND expires_at>now() RETURNING user_id").bind(hash(p.token)).fetch_optional(&mut *tx).await?;
    let id = id.ok_or_else(|| Error::bad("This reset link has expired or was already used."))?;
    sqlx::query("UPDATE users SET password_hash=$1 WHERE id=$2 AND NOT disabled")
        .bind(password)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE api_tokens SET revoked_at=now() WHERE user_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.event(
        id,
        None,
        "security",
        "Reset password and revoked sessions and API tokens",
        0,
    )
    .await;
    Ok(Json(json!({"success":true})))
}
pub async fn invitations(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "admin:users").await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'email',email,'role',role,'expires_at',expires_at,'used_at',used_at) FROM invitations ORDER BY created_at DESC LIMIT 100").fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
#[derive(Deserialize)]
pub struct Invite {
    pub email: String,
    pub role: String,
    pub days: i32,
}
pub async fn invite(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Invite>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:users").await?;
    if !valid_email(&p.email) || !(1..=30).contains(&p.days) {
        return Err(Error::bad(
            "Use a valid email and invitation expiry of 1–30 days.",
        ));
    }
    if p.role != "user" && u.role != "admin" {
        return Err(Error::bad("Only administrators can assign elevated roles."));
    }
    let valid: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM roles WHERE name=$1)")
        .bind(&p.role)
        .fetch_one(&app.db)
        .await?;
    if !valid {
        return Err(Error::bad("Unknown role."));
    }
    let id = Uuid::new_v4();
    let raw = token();
    sqlx::query("INSERT INTO invitations(id,email,role,token_hash,created_by,expires_at) VALUES($1,$2,$3,$4,$5,now()+$6*interval '1 day')").bind(id).bind(p.email.trim().to_lowercase()).bind(p.role).bind(hash(&raw)).bind(u.id).bind(p.days).execute(&app.db).await?;
    app.event(u.id, None, "admin", "Created an account invitation", 0)
        .await;
    Ok(Json(
        json!({"id":id,"url":format!("{}/account/register#invitation={raw}",app.public_url)}),
    ))
}
pub async fn revoke_invite(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:users").await?;
    sqlx::query("DELETE FROM invitations WHERE id=$1 AND used_at IS NULL")
        .bind(id)
        .execute(&app.db)
        .await?;
    app.event(u.id, None, "admin", "Revoked an invitation", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
pub async fn profile(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let value:Value=sqlx::query_scalar("SELECT jsonb_build_object('name',name,'username',username,'bio',bio,'avatar_image',avatar_image,'email_verified',email_verified,'created_at',created_at) FROM users WHERE id=$1").bind(u.id).fetch_one(&app.db).await?;
    Ok(Json(value))
}
#[derive(Deserialize)]
pub struct Profile {
    pub name: String,
    pub username: Option<String>,
    pub bio: String,
    pub avatar_image: Option<String>,
}
pub async fn save_profile(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Profile>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let username = p.username.filter(|s| !s.is_empty());
    if p.name.trim().is_empty()
        || p.name.len() > 80
        || p.bio.len() > 1000
        || username.as_ref().is_some_and(|v| !valid_username(v))
    {
        return Err(Error::bad(
            "Invalid profile. Username must contain 3–32 letters, numbers, underscores or hyphens.",
        ));
    }
    if let Some(ref id) = p.avatar_image {
        crate::media::own(&app, u.id, id).await?;
    }
    sqlx::query("UPDATE users SET name=$1,username=$2,bio=$3,avatar_image=$4 WHERE id=$5")
        .bind(p.name.trim())
        .bind(username.map(|v| v.to_lowercase()))
        .bind(p.bio)
        .bind(p.avatar_image)
        .bind(u.id)
        .execute(&app.db)
        .await
        .map_err(|e| {
            if e.as_database_error()
                .is_some_and(|v| v.is_unique_violation())
            {
                Error::bad("That username is already in use.")
            } else {
                e.into()
            }
        })?;
    Ok(Json(json!({"success":true})))
}
pub async fn history(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'method',method,'success',success,'agent',agent,'created_at',created_at) FROM login_history WHERE user_id=$1 ORDER BY created_at DESC LIMIT 100").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn export(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    auth::rate(&app, &format!("export:{}", u.id), 2, 3600).await?;
    let images: Vec<Value> =
        sqlx::query_scalar("SELECT to_jsonb(i)-'storage_key' FROM images i WHERE owner_id=$1")
            .bind(u.id)
            .fetch_all(&app.db)
            .await?;
    let versions: Vec<crate::versions::Version> =
        sqlx::query_as("SELECT * FROM image_versions WHERE owner_id=$1 ORDER BY created_at")
            .bind(u.id)
            .fetch_all(&app.db)
            .await?;
    let folders: Vec<Value> =
        sqlx::query_scalar("SELECT to_jsonb(f) FROM folders f WHERE owner_id=$1")
            .bind(u.id)
            .fetch_all(&app.db)
            .await?;
    let collections: Vec<Value> =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM collections c WHERE owner_id=$1")
            .bind(u.id)
            .fetch_all(&app.db)
            .await?;
    let events: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(e) FROM events e WHERE owner_id=$1 ORDER BY id DESC LIMIT 10000",
    )
    .bind(u.id)
    .fetch_all(&app.db)
    .await?;
    let mut records = serde_json::Map::new();
    for (name, query) in [
        ("files", "SELECT to_jsonb(f)-'storage_key'-'share_hash' FROM files f WHERE owner_id=$1"),
        ("account_profile", "SELECT jsonb_build_object('username',username,'bio',bio,'created_at',created_at,'email_verified',email_verified,'approved',approved) FROM users WHERE id=$1"),
        ("sessions", "SELECT to_jsonb(s)-'token_hash' FROM sessions s WHERE user_id=$1"),
        ("passkeys", "SELECT jsonb_build_object('id',id,'name',name,'created_at',created_at,'last_used_at',last_used_at) FROM passkeys WHERE user_id=$1"),
        ("delivery_analytics", "SELECT to_jsonb(e)-'visitor' FROM delivery_events e WHERE owner_id=$1 ORDER BY created_at DESC LIMIT 10000"),
        ("storage_history", "SELECT to_jsonb(s) FROM storage_samples s WHERE owner_id=$1 ORDER BY day"),
        ("delivery_usage", "SELECT to_jsonb(s) FROM account_usage s WHERE owner_id=$1 ORDER BY day"),
        ("submitted_reports", "SELECT jsonb_build_object('id',id,'image_id',image_id,'reason',reason,'status',status,'created_at',created_at) FROM content_reports WHERE reporter_id=$1"),
        ("notifications", "SELECT to_jsonb(n) FROM notifications n WHERE owner_id=$1 ORDER BY created_at DESC LIMIT 10000"),
        ("comments", "SELECT to_jsonb(c) FROM comments c WHERE author_id=$1 ORDER BY created_at DESC LIMIT 10000"),
        ("upload_requests", "SELECT to_jsonb(r)-'key_hash'-'key_cipher' FROM upload_requests r WHERE owner_id=$1"),
        ("webhooks", "SELECT to_jsonb(w)-'url_cipher'-'secret_cipher' FROM webhooks w WHERE owner_id=$1"),
        ("webhook_deliveries", "SELECT to_jsonb(d) FROM webhook_deliveries d JOIN webhooks w ON w.id=d.webhook_id WHERE w.owner_id=$1 ORDER BY d.created_at DESC LIMIT 10000"),
        ("tags", "SELECT to_jsonb(t) FROM tags t WHERE owner_id=$1"),
        ("saved_searches", "SELECT to_jsonb(s) FROM saved_searches s WHERE owner_id=$1"),
        ("profiles", "SELECT to_jsonb(p)-'token_hash' FROM profiles p WHERE owner_id=$1"),
        ("shares", "SELECT to_jsonb(s)-'token_hash'-'token_cipher'-'password_hash' FROM shares s WHERE owner_id=$1"),
        ("albums", "SELECT to_jsonb(a)-'password_hash' FROM albums a WHERE owner_id=$1"),
        ("collection_images", "SELECT to_jsonb(ci) FROM collection_images ci JOIN collections c ON c.id=ci.collection_id WHERE c.owner_id=$1"),
        ("folder_permissions", "SELECT to_jsonb(p) FROM folder_permissions p JOIN folders f ON f.id=p.folder_id WHERE f.owner_id=$1"),
        ("api_tokens", "SELECT to_jsonb(t)-'token_hash' FROM api_tokens t WHERE user_id=$1"),
        ("login_history", "SELECT to_jsonb(h) FROM login_history h WHERE user_id=$1 ORDER BY created_at DESC LIMIT 10000")
    ] {
        let rows: Vec<Value> = sqlx::query_scalar(query).bind(u.id).fetch_all(&app.db).await?;
        records.insert(name.into(), json!(rows));
    }
    Ok(Json(
        json!({"version":2,"exported_at":chrono::Utc::now(),"records":records,"account":u,"images":images,"image_versions":versions,"folders":folders,"collections":collections,"activity":events,"note":"Image binaries are available through authenticated original URLs and collection ZIP downloads. Secrets and authentication credentials are excluded."}),
    ))
}
#[derive(Deserialize)]
pub struct DeleteAccount {
    pub password: String,
    pub code: Option<String>,
    pub confirmation: String,
}
pub async fn delete_account(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<DeleteAccount>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    if p.confirmation != u.email {
        return Err(Error::bad(
            "Type your email address exactly to confirm account deletion.",
        ));
    }
    identity::verify_password(&app, u.id, &p.password).await?;
    crate::mfa::verify(&app, u.id, p.code.as_deref().unwrap_or("")).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(17042028)")
        .execute(&mut *tx)
        .await?;
    let admins: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM users WHERE role='admin' AND NOT disabled AND approved",
    )
    .fetch_one(&mut *tx)
    .await?;
    if u.role == "admin" && admins <= 1 {
        return Err(Error::bad(
            "Create another administrator before deleting this account.",
        ));
    }
    sqlx::query("DELETE FROM profiles WHERE owner_id=$1")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM images WHERE owner_id=$1")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE folders SET parent_id=NULL WHERE owner_id=$1")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
