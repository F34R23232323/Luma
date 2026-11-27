use crate::{
    auth,
    error::{Error, Result},
    identity,
    state::{token, App},
};
use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    Json,
};
use futures::StreamExt;
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Sha256;
use std::{net::SocketAddr, time::Duration};
use uuid::Uuid;
const EVENTS: &[&str] = &[
    "upload",
    "delete",
    "share.created",
    "share.expired",
    "quota.warning",
    "moderation",
];

#[derive(sqlx::FromRow)]
struct Hook {
    owner_id: Uuid,
    name: String,
    url_cipher: String,
    secret_cipher: String,
    kind: String,
    enabled: bool,
}
#[derive(Deserialize)]
pub struct HookInput {
    pub name: String,
    pub url: String,
    pub kind: String,
    pub events: Vec<String>,
    pub profile_id: Option<Uuid>,
}
#[derive(Deserialize, Default)]
pub struct Page {
    pub page: Option<i64>,
}
async fn client(raw: &str) -> Result<(url::Url, reqwest::Client)> {
    if raw.len() > 2048 {
        return Err(Error::bad("Webhook URL exceeds 2,048 characters."));
    }
    let url =
        url::Url::parse(raw).map_err(|_| Error::bad("Use a valid public HTTPS webhook URL."))?;
    let test_http = std::env::var("WEBHOOK_ALLOW_HTTP").ok().as_deref() == Some("true");
    if !(url.scheme() == "https" && url.port_or_known_default() == Some(443)
        || test_http && url.scheme() == "http" && url.port_or_known_default() == Some(80))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::bad(
            "Use a public HTTPS webhook on port 443 without URL credentials or fragments.",
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| Error::bad("Webhook has no hostname."))?
        .trim_matches(['[', ']']);
    let addresses: Vec<SocketAddr> = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::net::lookup_host((host, url.port_or_known_default().unwrap())),
    )
    .await
    .map_err(|_| Error::bad("Webhook DNS lookup timed out."))?
    .map_err(|_| Error::bad("Webhook hostname could not be resolved."))?
    .collect();
    if addresses.is_empty() || addresses.iter().any(|a| !crate::uploads::public_ip(a.ip())) {
        return Err(Error::bad(
            "Webhook destinations must resolve only to public internet addresses.",
        ));
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .resolve_to_addrs(host, &addresses)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(Error::internal)?;
    Ok((url, client))
}
pub async fn hooks(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',w.id,'name',w.name,'hostname',w.hostname,'kind',w.kind,'events',w.events,'profile_id',w.profile_id,'enabled',w.enabled,'dropped',w.dropped,'created_at',w.created_at,'pending',(SELECT count(*) FROM webhook_deliveries WHERE webhook_id=w.id AND status IN('pending','running')),'failed',(SELECT count(*) FROM webhook_deliveries WHERE webhook_id=w.id AND status='failed')) FROM webhooks w WHERE owner_id=$1 ORDER BY created_at DESC").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!({"webhooks":rows,"events":EVENTS})))
}
pub async fn create(
    State(app): State<App>,
    h: HeaderMap,
    Json(mut p): Json<HookInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    auth::rate(&app, &format!("hook-create:{}", u.id), 10, 3600).await?;
    p.events.sort();
    p.events.dedup();
    if p.name.trim().is_empty()
        || p.name.len() > 80
        || p.name.chars().any(char::is_control)
        || !["generic", "discord"].contains(&p.kind.as_str())
        || p.events.is_empty()
        || p.events.iter().any(|e| !EVENTS.contains(&e.as_str()))
    {
        return Err(Error::bad(
            "Choose a name, a supported webhook type and at least one event.",
        ));
    }
    let (url, _) = client(&p.url).await?;
    if p.kind == "discord"
        && (![Some("discord.com"), Some("discordapp.com")].contains(&url.domain())
            || !url.path().starts_with("/api/webhooks/"))
    {
        return Err(Error::bad(
            "Use a Discord /api/webhooks/ URL from discord.com.",
        ));
    }
    if let Some(profile) = p.profile_id {
        let owned:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM profiles WHERE id=$1 AND owner_id=$2 AND revoked_at IS NULL)").bind(profile).bind(u.id).fetch_one(&app.db).await?;
        if !owned {
            return Err(Error::missing());
        }
    }
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM webhooks WHERE owner_id=$1")
        .bind(u.id)
        .fetch_one(&mut *tx)
        .await?;
    if count >= 10 {
        return Err(Error::bad("An account can configure up to ten webhooks."));
    }
    let id = Uuid::new_v4();
    let secret = token();
    sqlx::query("INSERT INTO webhooks(id,owner_id,name,hostname,url_cipher,secret_cipher,kind,events,profile_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(id).bind(u.id).bind(p.name.trim()).bind(url.host_str().unwrap()).bind(identity::seal(&app,url.as_str())?).bind(identity::seal(&app,&secret)?).bind(p.kind).bind(p.events).bind(p.profile_id).execute(&mut *tx).await?;
    crate::operations::audit(
        &mut tx,
        u.id,
        None,
        &format!("Created outgoing webhook {id}"),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"id":id,"secret":secret})))
}
#[derive(Deserialize)]
pub struct HookPatch {
    pub enabled: bool,
}
pub async fn update(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<HookPatch>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let mut tx = app.db.begin().await?;
    // Match ingest's owner -> endpoint lock order before the audit-event FK.
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,71839))")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    let changed = sqlx::query("UPDATE webhooks SET enabled=$1 WHERE id=$2 AND owner_id=$3")
        .bind(p.enabled)
        .bind(id)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::missing());
    }
    if !p.enabled {
        sqlx::query("UPDATE webhook_deliveries SET status='cancelled',finished_at=now() WHERE webhook_id=$1 AND status='pending'").bind(id).execute(&mut *tx).await?;
    }
    crate::operations::audit(
        &mut tx,
        u.id,
        None,
        &format!(
            "{} outgoing webhook {id}",
            if p.enabled { "Enabled" } else { "Disabled" }
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
pub async fn remove(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,71839))")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM webhooks WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    crate::operations::audit(
        &mut tx,
        u.id,
        None,
        &format!("Removed outgoing webhook {id}"),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
pub async fn rotate(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let secret = token();
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    if sqlx::query("UPDATE webhooks SET secret_cipher=$1 WHERE id=$2 AND owner_id=$3")
        .bind(identity::seal(&app, &secret)?)
        .bind(id)
        .bind(u.id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 0
    {
        return Err(Error::missing());
    }
    crate::operations::audit(
        &mut tx,
        u.id,
        None,
        &format!("Rotated webhook signing secret {id}"),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"secret":secret})))
}
pub async fn test(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    auth::rate(&app, &format!("hook-test:{}", u.id), 10, 60).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,71839))")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    let delivery:Option<Uuid>=sqlx::query_scalar("INSERT INTO webhook_deliveries(webhook_id,payload) SELECT id,$1 FROM webhooks WHERE id=$2 AND owner_id=$3 AND enabled AND (SELECT count(*) FROM webhook_deliveries WHERE webhook_id=$2 AND status IN('pending','running'))<1000 RETURNING id").bind(json!({"event":"test","created_at":chrono::Utc::now(),"detail":"Luma webhook connection test"})).bind(id).bind(u.id).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({"id":delivery.ok_or_else(Error::missing)?})))
}
pub async fn deliveries(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(p): Query<Page>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    if !sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM webhooks WHERE id=$1 AND owner_id=$2)",
    )
    .bind(id)
    .bind(u.id)
    .fetch_one(&app.db)
    .await?
    {
        return Err(Error::missing());
    }
    let rows:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(d) FROM webhook_deliveries d WHERE webhook_id=$1 ORDER BY created_at DESC LIMIT 50 OFFSET $2").bind(id).bind(p.page.unwrap_or(0).clamp(0,100000)*50).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn retry(
    State(app): State<App>,
    h: HeaderMap,
    Path((hook, id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    auth::rate(&app, &format!("hook-retry:{}", u.id), 30, 60).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,71839))")
        .bind(hook.to_string())
        .execute(&mut *tx)
        .await?;
    let changed=sqlx::query("UPDATE webhook_deliveries d SET status='pending',attempts=0,error=NULL,available_at=now(),finished_at=NULL FROM webhooks w WHERE d.id=$1 AND d.webhook_id=$2 AND w.id=d.webhook_id AND w.owner_id=$3 AND w.enabled AND d.status IN('failed','cancelled') AND (SELECT count(*) FROM webhook_deliveries WHERE webhook_id=$2 AND status IN('pending','running'))<1000").bind(id).bind(hook).bind(u.id).execute(&mut *tx).await?;
    if changed.rows_affected() == 0 {
        return Err(Error::bad(
            "Retry requires a failed or cancelled delivery, an enabled endpoint and queue space.",
        ));
    }
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
async fn send(app: &App, hook: &Hook, id: Uuid, payload: &Value) -> Result<(i32, bool)> {
    let raw = identity::unseal(app, &hook.url_cipher)?;
    let (url, client) = client(&raw).await?;
    let payload = if hook.kind == "discord" {
        json!({"content":format!("Luma · {}\n{}",payload["event"].as_str().unwrap_or("event"),payload["detail"].as_str().unwrap_or("")),"allowed_mentions":{"parse":[]}})
    } else {
        payload.clone()
    };
    let bytes = serde_json::to_vec(&payload)?;
    let timestamp = chrono::Utc::now().timestamp().to_string();
    let secret = identity::unseal(app, &hook.secret_cipher)?;
    let mut signature =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(Error::internal)?;
    signature.update(timestamp.as_bytes());
    signature.update(b".");
    signature.update(&bytes);
    let signature = hex::encode(signature.finalize().into_bytes());
    let response = client
        .post(url)
        .header("Content-Type", "application/json")
        .header("User-Agent", "Luma webhook worker")
        .header("X-Luma-Delivery", id.to_string())
        .header("X-Luma-Timestamp", timestamp)
        .header("X-Luma-Signature", format!("sha256={signature}"))
        .body(bytes)
        .send()
        .await
        .map_err(|_| Error::bad("Webhook connection failed or timed out."))?;
    let status = response.status();
    // Responses are never persisted: they can contain credentials or untrusted markup.
    let read = async {
        let mut stream = response.bytes_stream();
        let mut size = 0;
        while let Some(chunk) = stream.next().await {
            size += chunk
                .map_err(|_| Error::bad("Webhook response was interrupted."))?
                .len();
            if size > 32768 {
                return Err(Error::bad("Webhook response exceeded 32 KB."));
            }
        }
        Ok(())
    };
    tokio::time::timeout(Duration::from_secs(12), read)
        .await
        .map_err(|_| Error::bad("Webhook response timed out."))??;
    Ok((
        i32::from(status.as_u16()),
        status.is_server_error() || status.as_u16() == 408 || status.as_u16() == 429,
    ))
}
pub async fn worker(app: App) {
    loop {
        if let Err(e) = iteration(&app).await {
            tracing::warn!(status=%e.0,"Webhook worker iteration failed");
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
async fn iteration(app: &App) -> Result<()> {
    sqlx::query("UPDATE webhook_deliveries SET status='pending',available_at=now() WHERE status='running' AND locked_at<now()-interval '2 minutes'").execute(&app.db).await?;
    let job:Option<(Uuid,Uuid,Value,i32)>=sqlx::query_as("UPDATE webhook_deliveries SET status='running',locked_at=now(),attempts=attempts+1 WHERE id=(SELECT d.id FROM webhook_deliveries d JOIN webhooks w ON w.id=d.webhook_id JOIN users u ON u.id=w.owner_id WHERE d.status='pending' AND d.available_at<=now() AND w.enabled AND NOT u.disabled AND u.approved AND u.email_verified ORDER BY d.created_at FOR UPDATE OF d SKIP LOCKED LIMIT 1) RETURNING id,webhook_id,payload,attempts").fetch_optional(&app.db).await?;
    let Some((id, hook, payload, attempts)) = job else {
        return Ok(());
    };
    let Some(hook) = sqlx::query_as::<_, Hook>("SELECT * FROM webhooks WHERE id=$1")
        .bind(hook)
        .fetch_optional(&app.db)
        .await?
    else {
        return Ok(());
    };
    if !hook.enabled {
        sqlx::query(
            "UPDATE webhook_deliveries SET status='cancelled',finished_at=now() WHERE id=$1",
        )
        .bind(id)
        .execute(&app.db)
        .await?;
        return Ok(());
    }
    let result = send(app, &hook, id, &payload).await;
    let (code, retry, error) = match result {
        Ok((code, retry)) => (
            Some(code),
            retry,
            if (200..300).contains(&code) {
                None
            } else {
                Some(format!(
                    "Endpoint returned HTTP {code}; redirects are not followed."
                ))
            },
        ),
        Err(e) => (None, true, Some(e.1)),
    };
    let status = if error.is_none() {
        "done"
    } else if retry && attempts < 6 {
        "pending"
    } else {
        "failed"
    };
    let delay = 30i64 * 2i64.pow((attempts - 1).clamp(0, 8) as u32);
    sqlx::query("UPDATE webhook_deliveries SET status=$1,response_code=$2,error=$3,available_at=now()+$4*interval '1 second',finished_at=CASE WHEN $1='pending' THEN NULL ELSE now() END WHERE id=$5").bind(status).bind(code).bind(error).bind(delay).bind(id).execute(&app.db).await?;
    if status == "failed" {
        app.event(
            hook.owner_id,
            None,
            "integration",
            &format!(
                "Webhook {} could not be delivered after {attempts} attempts.",
                hook.name
            ),
            0,
        )
        .await;
    }
    Ok(())
}
pub async fn maintenance(app: &App) -> Result<()> {
    sqlx::query("WITH expired AS(UPDATE shares SET expiration_notified_at=now() WHERE expires_at<=now() AND expiration_notified_at IS NULL AND revoked_at IS NULL RETURNING owner_id,image_id) INSERT INTO events(owner_id,image_id,kind,detail) SELECT owner_id,image_id,'share.expired','Share link expired' FROM expired").execute(&app.db).await?;
    sqlx::query("DELETE FROM webhook_deliveries WHERE created_at<now()-interval '30 days' AND status NOT IN('pending','running')").execute(&app.db).await?;
    sqlx::query("DELETE FROM notifications WHERE created_at<now()-interval '90 days'")
        .execute(&app.db)
        .await?;
    sqlx::query("DELETE FROM notifications WHERE id IN(SELECT id FROM(SELECT id,row_number() OVER(PARTITION BY owner_id ORDER BY id DESC) n FROM notifications) ranked WHERE n>1000 LIMIT 5000)").execute(&app.db).await?;
    sqlx::query("DELETE FROM quota_notifications WHERE day<current_date-1")
        .execute(&app.db)
        .await?;
    Ok(())
}
pub async fn notifications(
    State(app): State<App>,
    h: HeaderMap,
    Query(p): Query<Page>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(n) FROM notifications n WHERE owner_id=$1 ORDER BY id DESC LIMIT 50 OFFSET $2").bind(u.id).bind(p.page.unwrap_or(0).clamp(0,100000)*50).fetch_all(&app.db).await?;
    let unread: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notifications WHERE owner_id=$1 AND read_at IS NULL",
    )
    .bind(u.id)
    .fetch_one(&app.db)
    .await?;
    Ok(Json(json!({"notifications":rows,"unread":unread})))
}
pub async fn read_notifications(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    sqlx::query("UPDATE notifications SET read_at=now() WHERE owner_id=$1 AND read_at IS NULL")
        .bind(u.id)
        .execute(&app.db)
        .await?;
    Ok(Json(json!({"success":true})))
}
pub async fn remove_notification(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    sqlx::query("DELETE FROM notifications WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    Ok(Json(json!({"success":true})))
}
