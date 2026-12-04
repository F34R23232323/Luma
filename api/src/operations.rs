use crate::{
    auth,
    error::{Error, Result},
    identity::{self, Policy},
    media,
    state::App,
};
use axum::{
    extract::{Path, Query, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use futures::StreamExt;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;
#[derive(Clone)]
pub struct Metered {
    pub owner: Uuid,
    pub bytes: i64,
    pub archive: bool,
}

pub async fn audit(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    actor: Uuid,
    image: Option<&str>,
    detail: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO events(owner_id,image_id,kind,detail) VALUES($1,$2,'admin',$3)")
        .bind(actor)
        .bind(image)
        .bind(detail)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
pub async fn log(app: &App, component: &str, level: &str, message: &str, job: Option<i64>) {
    if sqlx::query("INSERT INTO operation_logs(component,level,message,job_id) VALUES($1,$2,$3,$4)")
        .bind(component)
        .bind(level)
        .bind(message)
        .bind(job)
        .execute(&app.db)
        .await
        .is_err()
    {
        tracing::warn!("Operational log persistence failed");
    }
}
pub async fn guard(State(app): State<App>, req: Request, next: Next) -> Result<Response> {
    let head = req.method() == axum::http::Method::HEAD;
    let path = req.uri().path();
    if path == "/api/v1/health"
        || path == "/api/v1/domain-host"
        || path.starts_with("/.well-known/")
    {
        return Ok(next.run(req).await);
    }
    let policy = Policy::load(&app).await?;
    if policy.maintenance
        && !path.starts_with("/api/v1/auth/")
        && !path.starts_with("/api/v1/admin")
    {
        let admin = auth::user(&app, req.headers()).await.is_ok_and(|u| {
            u.permissions
                .iter()
                .any(|p| p == "*" || p == "admin:settings")
        });
        if !admin {
            return Err(Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "This instance is undergoing maintenance. Please return shortly.".into(),
            ));
        }
    }
    if policy.api_requests_per_minute > 0
        && path.starts_with("/api/v1/")
        && !path.starts_with("/api/v1/admin")
        && !path.starts_with("/api/v1/auth/")
    {
        if let Ok(u) = auth::user(&app, req.headers()).await {
            auth::rate(
                &app,
                &format!("api-account:{}", u.id),
                policy.api_requests_per_minute,
                60,
            )
            .await?;
        }
    }
    let mut response = next.run(req).await;
    if let Some(meter) = response.extensions_mut().remove::<Metered>() {
        if !head {
            bandwidth(&app, meter.owner, meter.bytes).await?;
            if meter.archive {
                app.event(
                    meter.owner,
                    None,
                    "download",
                    "Downloaded archive",
                    meter.bytes,
                )
                .await;
            }
        }
    }
    Ok(response)
}
pub async fn upload_check(app: &App, owner: Uuid, input: &std::path::Path) -> Result<Policy> {
    let policy = Policy::load(app).await?;
    let maximum = if policy.max_upload_bytes == 0 {
        app.config.uploads.max_file_bytes
    } else {
        policy
            .max_upload_bytes
            .min(app.config.uploads.max_file_bytes)
    };
    if tokio::fs::metadata(input).await?.len() > maximum as u64 {
        return Err(Error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "This image exceeds the instance upload limit.".into(),
        ));
    }
    auth::rate(
        app,
        &format!("upload-total:{owner}"),
        policy.uploads_per_minute,
        60,
    )
    .await?;
    crate::scanner::scan(app, input).await?;
    Ok(policy)
}
// The caller holds the owner's row lock. Keep the count and image commit atomic.
pub async fn count_upload(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    owner: Uuid,
    policy: &Policy,
) -> Result<()> {
    let personal: i32 = sqlx::query_scalar("SELECT daily_upload_limit FROM users WHERE id=$1")
        .bind(owner)
        .fetch_one(&mut **tx)
        .await?;
    let limit = if personal > 0 {
        personal
    } else {
        policy.daily_upload_limit
    };
    let count:i64=sqlx::query_scalar("INSERT INTO account_usage(owner_id,day,uploads) VALUES($1,current_date,1) ON CONFLICT(owner_id,day) DO UPDATE SET uploads=account_usage.uploads+1 RETURNING uploads").bind(owner).fetch_one(&mut **tx).await?;
    if limit > 0 && count > limit as i64 {
        return Err(Error(
            StatusCode::TOO_MANY_REQUESTS,
            "This account's daily upload limit has been reached.".into(),
        ));
    }
    Ok(())
}
pub async fn bandwidth(app: &App, owner: Uuid, bytes: i64) -> Result<()> {
    reserve_delivery(app, owner, bytes, None).await
}
pub async fn reserve_delivery(
    app: &App,
    owner: Uuid,
    bytes: i64,
    share: Option<crate::sharing::PendingCount>,
) -> Result<()> {
    if bytes <= 0 {
        return Ok(());
    }
    let policy = Policy::load(app).await?;
    let mut tx = app.db.begin().await?;
    let personal: i64 =
        sqlx::query_scalar("SELECT bandwidth_limit FROM users WHERE id=$1 FOR UPDATE")
            .bind(owner)
            .fetch_one(&mut *tx)
            .await?;
    let limit = if personal > 0 {
        personal
    } else {
        policy.monthly_bandwidth_limit
    };
    if limit > 0 {
        let used:i64=sqlx::query_scalar("SELECT COALESCE(sum(bandwidth),0)::bigint FROM account_usage WHERE owner_id=$1 AND day>=date_trunc('month',current_date)::date").bind(owner).fetch_one(&mut *tx).await?;
        if used.saturating_add(bytes) > limit {
            return Err(Error(
                StatusCode::TOO_MANY_REQUESTS,
                "This account's monthly image bandwidth limit has been reached.".into(),
            ));
        }
    }
    if let Some(share) = share {
        crate::sharing::count(&mut tx, share).await?;
    }
    sqlx::query("INSERT INTO account_usage(owner_id,day,bandwidth) VALUES($1,current_date,$2) ON CONFLICT(owner_id,day) DO UPDATE SET bandwidth=account_usage.bandwidth+excluded.bandwidth").bind(owner).bind(bytes).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
#[derive(Deserialize, Default)]
pub struct List {
    pub page: Option<i64>,
    pub q: Option<String>,
    pub owner: Option<Uuid>,
    pub status: Option<String>,
}
pub async fn images(
    State(app): State<App>,
    h: HeaderMap,
    Query(p): Query<List>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "moderate").await?;
    let mut q=QueryBuilder::<Postgres>::new("SELECT jsonb_build_object('id',i.id,'title',i.title,'owner_id',i.owner_id,'owner',u.name,'extension',i.extension,'size',i.size,'visibility',i.visibility,'blocked',i.moderation_blocked,'deleted',i.deleted_at IS NOT NULL,'created_at',i.created_at,'source',i.source) FROM images i JOIN users u ON u.id=i.owner_id WHERE true");
    if let Some(owner) = p.owner {
        q.push(" AND i.owner_id=").push_bind(owner);
    }
    if let Some(text) = p.q.filter(|v| !v.is_empty()) {
        if text.len() > 200 {
            return Err(Error::bad("Search is too long."));
        }
        q.push(" AND (i.title ILIKE ")
            .push_bind(format!("%{text}%"))
            .push(" OR i.id=")
            .push_bind(text)
            .push(")");
    }
    if p.status.as_deref() == Some("blocked") {
        q.push(" AND i.moderation_blocked");
    }
    q.push(" ORDER BY i.created_at DESC LIMIT 51 OFFSET ")
        .push_bind(p.page.unwrap_or(0).clamp(0, 100000) * 50);
    let mut rows: Vec<Value> = q.build_query_scalar().fetch_all(&app.db).await?;
    let more = rows.len() > 50;
    rows.truncate(50);
    Ok(Json(json!({"images":rows,"more":more})))
}
pub async fn preview(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "moderate").await?;
    auth::rate(&app, &format!("moderation-preview:{}", u.id), 60, 60).await?;
    let im = sqlx::query_as::<_, media::Image>("SELECT * FROM images WHERE id=$1")
        .bind(&id)
        .fetch_optional(&app.db)
        .await?
        .ok_or_else(Error::missing)?;
    let mut tx = app.db.begin().await?;
    audit(&mut tx, u.id, Some(&id), "Inspected image for moderation").await?;
    tx.commit().await?;
    let data = crate::processing::variant(
        &app,
        &im.storage_key,
        &im.id,
        &crate::processing::Transform {
            w: Some(600),
            format: Some(if im.frames > 1 { "gif" } else { "webp" }.into()),
            ..Default::default()
        },
    )
    .await?;
    Ok((
        [
            (
                "content-type",
                if im.frames > 1 {
                    "image/gif"
                } else {
                    "image/webp"
                },
            ),
            ("cache-control", "private, no-store"),
        ],
        data,
    )
        .into_response())
}
#[derive(Deserialize)]
pub struct Moderate {
    pub blocked: bool,
    pub reason: String,
}
fn reason(v: &str) -> Result<()> {
    if !(5..=2000).contains(&v.trim().len())
        || v.chars()
            .any(|c| c.is_control() && !['\n', '\t'].contains(&c))
    {
        return Err(Error::bad("Provide a reason of 5–2,000 characters."));
    }
    Ok(())
}
pub async fn moderate(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(p): Json<Moderate>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "moderate").await?;
    reason(&p.reason)?;
    let mut tx = app.db.begin().await?;
    let r = sqlx::query("UPDATE images SET moderation_blocked=$1,updated_at=now() WHERE id=$2")
        .bind(p.blocked)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::missing());
    }
    audit(
        &mut tx,
        u.id,
        Some(&id),
        &format!(
            "{} image: {}",
            if p.blocked { "Blocked" } else { "Released" },
            p.reason.trim()
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
#[derive(Deserialize)]
pub struct ReportInput {
    pub reason: String,
    pub share: Option<String>,
    pub album: Option<String>,
}
pub async fn report(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(p): Json<ReportInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    reason(&p.reason)?;
    auth::rate(&app, &format!("content-reports:{}", u.id), 10, 3600).await?;
    media::authorize(&app, &h, &id, p.share.as_deref(), p.album.as_deref()).await?;
    let report = Uuid::new_v4();
    let added=sqlx::query("INSERT INTO content_reports(id,image_id,reporter_id,reason) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING").bind(report).bind(id).bind(u.id).bind(p.reason.trim()).execute(&app.db).await?.rows_affected()>0;
    Ok(Json(json!({"success":true,"created":added})))
}
pub async fn reports(
    State(app): State<App>,
    h: HeaderMap,
    Query(p): Query<List>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "moderate").await?;
    let status = p.status.unwrap_or("open".into());
    if !["open", "dismissed", "removed"].contains(&status.as_str()) {
        return Err(Error::bad("Invalid report status."));
    }
    let rows:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(r) FROM content_reports r WHERE status=$1 ORDER BY created_at DESC LIMIT 50 OFFSET $2").bind(status).bind(p.page.unwrap_or(0).clamp(0,100000)*50).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
#[derive(Deserialize)]
pub struct Resolution {
    pub action: String,
    pub reason: String,
}
pub async fn resolve(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<Resolution>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "moderate").await?;
    reason(&p.reason)?;
    if !["dismissed", "removed"].contains(&p.action.as_str()) {
        return Err(Error::bad("Dismiss the report or block the image."));
    }
    let mut tx = app.db.begin().await?;
    let image:Option<String>=sqlx::query_scalar("UPDATE content_reports SET status=$1,resolution=$2,resolved_by=$3,resolved_at=now() WHERE id=$4 AND status='open' RETURNING image_id").bind(&p.action).bind(p.reason.trim()).bind(u.id).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(Error::missing)?;
    if p.action == "removed" {
        sqlx::query("UPDATE images SET moderation_blocked=true,updated_at=now() WHERE id=$1")
            .bind(&image)
            .execute(&mut *tx)
            .await?;
    }
    audit(
        &mut tx,
        u.id,
        image.as_deref(),
        &format!("Resolved report {id} ({}): {}", p.action, p.reason.trim()),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
pub async fn system(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "admin:storage").await?;
    let database = sqlx::query("SELECT 1").execute(&app.db).await.is_ok();
    let redis = redis::cmd("PING")
        .query_async::<String>(&mut app.redis.clone())
        .await
        .is_ok();
    let storage = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        app.store.list(None).next().await.is_none_or(|r| r.is_ok())
    })
    .await
    .unwrap_or(false);
    let (files, bytes) = cache_summary(&app, false).await?;
    let totals:Value=sqlx::query_scalar("SELECT jsonb_build_object('accounts',(SELECT count(*) FROM users),'images',(SELECT count(*) FROM images),'storage',(SELECT COALESCE(sum(size),0) FROM images)+(SELECT COALESCE(sum(size),0) FROM image_versions)+(SELECT COALESCE(sum(size),0) FROM files),'bandwidth_month',(SELECT COALESCE(sum(bandwidth),0) FROM account_usage WHERE day>=date_trunc('month',current_date)::date))").fetch_one(&app.db).await?;
    Ok(Json(
        json!({"database":database,"redis":redis,"storage":storage,"provider":app.config.storage.provider,"cache_files":files,"cache_bytes":bytes,"processing":app.config.processing,"max_upload_bytes":app.config.uploads.max_file_bytes,"totals":totals,"analytics_dropped":app.analytics.dropped.load(std::sync::atomic::Ordering::Relaxed)}),
    ))
}
async fn cache_summary(app: &App, remove: bool) -> Result<(u64, u64)> {
    let mut entries = tokio::fs::read_dir(app.data.join("cache")).await?;
    let mut files = 0;
    let mut bytes = 0;
    while let Some(e) = entries.next_entry().await? {
        let name = e.file_name();
        let s = name.to_string_lossy();
        if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let m = e.metadata().await?;
        if !m.is_file() {
            continue;
        }
        if remove {
            match tokio::fs::remove_file(e.path()).await {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            }
        }
        files += 1;
        bytes += m.len();
    }
    Ok((files, bytes))
}
pub async fn clear_cache(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:storage").await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(78427)")
        .execute(&mut *tx)
        .await?;
    audit(&mut tx, u.id, None, "Requested transformation cache clear").await?;
    tx.commit().await?;
    // Keep the admission lock while clearing, without holding an audit record uncommitted.
    let mut lock = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(78427)")
        .execute(&mut *lock)
        .await?;
    let (files, bytes) = cache_summary(&app, true).await?;
    lock.commit().await?;
    Ok(Json(json!({"files":files,"bytes":bytes})))
}
pub async fn jobs(
    State(app): State<App>,
    h: HeaderMap,
    Query(p): Query<List>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "admin:jobs").await?;
    if p.status
        .as_deref()
        .is_some_and(|s| !["pending", "running", "done", "failed", "cancelled"].contains(&s))
    {
        return Err(Error::bad("Invalid job status."));
    }
    let rows:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(j) FROM jobs j WHERE ($1::text IS NULL OR status=$1) ORDER BY id DESC LIMIT 50 OFFSET $2").bind(p.status).bind(p.page.unwrap_or(0).clamp(0,100000)*50).fetch_all(&app.db).await?;
    let workers:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'seen_at',seen_at,'job_id',job_id,'healthy',seen_at>now()-interval '90 seconds') FROM worker_heartbeats ORDER BY seen_at DESC LIMIT 20").fetch_all(&app.db).await?;
    Ok(Json(json!({"jobs":rows,"workers":workers})))
}
#[derive(Deserialize)]
pub struct JobAction {
    pub action: String,
}
pub async fn job(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(p): Json<JobAction>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:jobs").await?;
    let mut tx = app.db.begin().await?;
    let result=match p.action.as_str(){
 "retry"=>sqlx::query("UPDATE jobs SET status='pending',attempts=0,error=NULL,available_at=now() WHERE id=$1 AND status IN('failed','cancelled')").bind(id).execute(&mut *tx).await?,
 "cancel"=>sqlx::query("UPDATE jobs SET status='cancelled' WHERE id=$1 AND status IN('pending','failed')").bind(id).execute(&mut *tx).await?,
 _=>return Err(Error::bad("Choose retry or cancel."))};
    if result.rows_affected() == 0 {
        return Err(Error::bad(
            "The job has changed or cannot be changed while running.",
        ));
    }
    audit(
        &mut tx,
        u.id,
        None,
        &format!("{} processing job {id}", p.action),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
pub async fn logs(
    State(app): State<App>,
    h: HeaderMap,
    Query(p): Query<List>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "admin:logs").await?;
    let page = p.page.unwrap_or(0).clamp(0, 100000) * 50;
    let audit:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(e) FROM audit_events e WHERE ($1::text IS NULL OR detail ILIKE '%'||$1||'%') ORDER BY id DESC LIMIT 50 OFFSET $2").bind(p.q).bind(page).fetch_all(&app.db).await?;
    let application: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(e) FROM operation_logs e ORDER BY id DESC LIMIT 50 OFFSET $1",
    )
    .bind(page)
    .fetch_all(&app.db)
    .await?;
    Ok(Json(json!({"audit":audit,"application":application})))
}
pub async fn tokens(
    State(app): State<App>,
    h: HeaderMap,
    Query(p): Query<List>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "admin:users").await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',t.id,'name',t.name,'user_id',t.user_id,'owner',u.name,'scopes',t.scopes,'rate_limit',t.rate_limit,'expires_at',t.expires_at,'revoked_at',t.revoked_at,'last_used_at',t.last_used_at,'created_at',t.created_at) FROM api_tokens t JOIN users u ON u.id=t.user_id WHERE ($1::uuid IS NULL OR t.user_id=$1) ORDER BY t.created_at DESC LIMIT 50 OFFSET $2").bind(p.owner).bind(p.page.unwrap_or(0).clamp(0,100000)*50).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn revoke_token(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:users").await?;
    let mut tx = app.db.begin().await?;
    // Delegated account managers cannot revoke elevated accounts' tokens.
    let changed=sqlx::query("UPDATE api_tokens t SET revoked_at=now() FROM users u WHERE t.id=$1 AND t.user_id=u.id AND ($2 OR u.role='user')").bind(id).bind(u.role=="admin").execute(&mut *tx).await?;
    if changed.rows_affected() == 0 {
        return Err(Error::missing());
    }
    audit(&mut tx, u.id, None, &format!("Revoked API token {id}")).await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
