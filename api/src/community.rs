use crate::{
    auth,
    error::{Error, Result},
    identity::{self, Policy},
    media,
    state::{hash, token, App},
    uploads,
};
use axum::{
    extract::{ConnectInfo, Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::SocketAddr;
use uuid::Uuid;

#[derive(Deserialize, Default)]
pub struct Access {
    pub share: Option<String>,
    pub album: Option<String>,
    pub page: Option<i64>,
    pub q: Option<String>,
}
pub async fn explore(State(app): State<App>, Query(q): Query<Access>) -> Result<Json<Value>> {
    if !Policy::load(&app).await?.explore {
        return Err(Error::missing());
    }
    let query = q.q.unwrap_or_default();
    if query.len() > 200 {
        return Err(Error::bad("Search is too long."));
    }
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',i.id,'title',i.title,'extension',i.extension,'width',i.width,'height',i.height,'created_at',i.created_at,'author',u.name,'tags',i.tags) FROM images i JOIN users u ON u.id=i.owner_id WHERE i.explore AND i.visibility='public' AND i.deleted_at IS NULL AND NOT i.moderation_blocked AND (i.expires_at IS NULL OR i.expires_at>now()) AND NOT u.disabled AND u.approved AND u.email_verified AND ($1='' OR i.title ILIKE '%'||$1||'%' OR EXISTS(SELECT 1 FROM unnest(i.tags) t WHERE t ILIKE '%'||$1||'%')) ORDER BY i.created_at DESC,i.id LIMIT 40 OFFSET $2").bind(query).bind(q.page.unwrap_or(0).clamp(0,10000)*40).fetch_all(&app.db).await?;
    Ok(Json(json!({"images":rows})))
}
pub async fn comments(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<Access>,
) -> Result<Json<Value>> {
    let im = media::authorize(&app, &h, &id, q.share.as_deref(), q.album.as_deref()).await?;
    let user = auth::user(&app, &h).await.ok();
    let owner = user.as_ref().is_some_and(|u| u.id == im.owner_id);
    let moderator = user
        .as_ref()
        .is_some_and(|u| u.permissions.iter().any(|p| p == "*" || p == "moderate"));
    let available = Policy::load(&app).await?.comments;
    let enabled = available && im.comments_enabled;
    let rows: Vec<Value> = if enabled {
        sqlx::query_scalar("SELECT jsonb_build_object('id',c.id,'body',c.body,'author',COALESCE(u.name,'Deleted account'),'created_at',c.created_at,'can_delete',($2 OR c.author_id=$3)) FROM comments c LEFT JOIN users u ON u.id=c.author_id WHERE c.image_id=$1 ORDER BY c.created_at,c.id LIMIT 50 OFFSET $4").bind(&id).bind(owner||moderator).bind(user.as_ref().map(|u|u.id)).bind(q.page.unwrap_or(0).clamp(0,1000)*50).fetch_all(&app.db).await?
    } else {
        vec![]
    };
    Ok(Json(
        json!({"available":available,"enabled":enabled,"owner":owner,"signed_in":user.is_some(),"comments":rows}),
    ))
}
#[derive(Deserialize)]
pub struct CommentInput {
    pub body: String,
}
pub async fn add_comment(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<Access>,
    Json(p): Json<CommentInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "library").await?;
    let im = media::authorize(&app, &h, &id, q.share.as_deref(), q.album.as_deref()).await?;
    if !Policy::load(&app).await?.comments || !im.comments_enabled {
        return Err(Error::missing());
    }
    let body = p.body.trim();
    if body.is_empty()
        || body.chars().count() > 2000
        || body
            .chars()
            .any(|c| c.is_control() && !['\n', '\t', '\r'].contains(&c))
    {
        return Err(Error::bad("Write a comment of 1–2,000 characters."));
    }
    auth::rate(&app, &format!("comments:{}", u.id), 10, 60).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT id FROM images WHERE id=$1 FOR UPDATE")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM comments WHERE image_id=$1")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    if count >= 1000 {
        return Err(Error::bad(
            "This image has reached its 1,000-comment limit.",
        ));
    }
    let cid = Uuid::new_v4();
    sqlx::query("INSERT INTO comments(id,image_id,author_id,body) VALUES($1,$2,$3,$4)")
        .bind(cid)
        .bind(&id)
        .bind(u.id)
        .bind(body)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO events(owner_id,image_id,kind,detail) VALUES($1,$2,'comment','Added an image comment')").bind(u.id).bind(&id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({"id":cid})))
}
#[derive(Deserialize)]
pub struct DeleteComment {
    pub reason: Option<String>,
}
pub async fn delete_comment(
    State(app): State<App>,
    h: HeaderMap,
    Path((image, id)): Path<(String, Uuid)>,
    Json(p): Json<DeleteComment>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let row:Option<(Uuid,Option<Uuid>)>=sqlx::query_as("SELECT i.owner_id,c.author_id FROM comments c JOIN images i ON i.id=c.image_id WHERE c.id=$1 AND c.image_id=$2").bind(id).bind(&image).fetch_optional(&app.db).await?;
    let (owner, author) = row.ok_or_else(Error::missing)?;
    let moderator = u.permissions.iter().any(|p| p == "*" || p == "moderate");
    if author != Some(u.id) && owner != u.id && !moderator {
        return Err(Error::missing());
    }
    let reason = p.reason.unwrap_or_default();
    if author != Some(u.id) && (reason.trim().len() < 5 || reason.len() > 1000) {
        return Err(Error::bad(
            "Give a moderation reason of 5–1,000 characters.",
        ));
    }
    let mut tx = app.db.begin().await?;
    sqlx::query("DELETE FROM comments WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if author != Some(u.id) {
        crate::operations::audit(
            &mut tx,
            u.id,
            Some(&image),
            &format!("Removed comment {id}: {}", reason.trim()),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}

#[derive(Deserialize)]
pub struct RequestInput {
    pub title: String,
    pub description: Option<String>,
    pub folder_id: Option<Uuid>,
    pub expires_hours: i32,
    pub max_files: i32,
    pub max_file_bytes: i64,
    pub max_total_bytes: i64,
}
pub async fn requests(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(r)-'key_hash'-'key_cipher' FROM upload_requests r WHERE owner_id=$1 ORDER BY created_at DESC LIMIT 100").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn create_request(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<RequestInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "share").await?;
    identity::permission(&app, &u, "upload").await?;
    let policy = Policy::load(&app).await?;
    if !policy.upload_requests {
        return Err(Error::missing());
    }
    let description = p.description.unwrap_or_default();
    if p.title.trim().is_empty()
        || p.title.len() > 120
        || description.len() > 2000
        || !(1..=720).contains(&p.expires_hours)
        || !(1..=500).contains(&p.max_files)
        || !(1..=app.config.uploads.max_file_bytes).contains(&p.max_file_bytes)
        || p.max_total_bytes < p.max_file_bytes
        || p.max_total_bytes > 1024 * 1024 * 1024 * 5i64
    {
        return Err(Error::bad(
            "Use a title, 1–500 files, 1–720 hours and a total budget up to 5 GiB.",
        ));
    }
    media::folder_owned(&app, u.id, p.folder_id).await?;
    auth::rate(&app, &format!("request-create:{}", u.id), 20, 3600).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM upload_requests WHERE owner_id=$1 AND revoked_at IS NULL AND expires_at>now()").bind(u.id).fetch_one(&mut *tx).await?;
    if count >= 20 {
        return Err(Error::bad(
            "Revoke an active request before creating another. The limit is 20.",
        ));
    }
    let id = Uuid::new_v4();
    let key = token();
    sqlx::query("INSERT INTO upload_requests(id,owner_id,folder_id,title,description,key_hash,key_cipher,max_files,max_file_bytes,max_total_bytes,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,now()+$11*interval '1 hour')").bind(id).bind(u.id).bind(p.folder_id).bind(p.title.trim()).bind(description).bind(hash(&key)).bind(identity::seal(&app,&key)?).bind(p.max_files).bind(p.max_file_bytes).bind(p.max_total_bytes).bind(p.expires_hours).execute(&mut *tx).await?;
    sqlx::query(
        "INSERT INTO events(owner_id,kind,detail) VALUES($1,'share','Created an upload request')",
    )
    .bind(u.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(
        json!({"id":id,"url":format!("{}/collect/{id}#key={key}",app.public_url)}),
    ))
}
pub async fn request_link(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let cipher:Option<String>=sqlx::query_scalar("SELECT key_cipher FROM upload_requests WHERE id=$1 AND owner_id=$2 AND revoked_at IS NULL AND expires_at>now()").bind(id).bind(u.id).fetch_optional(&app.db).await?;
    let key = identity::unseal(&app, &cipher.ok_or_else(Error::missing)?)?;
    Ok(Json(
        json!({"url":format!("{}/collect/{id}#key={key}",app.public_url)}),
    ))
}
pub async fn revoke_request(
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
    sqlx::query("UPDATE upload_requests SET revoked_at=now() WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO events(owner_id,kind,detail) VALUES($1,'share','Revoked an upload request')",
    )
    .bind(u.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
#[derive(sqlx::FromRow)]
struct CollectionRequest {
    id: Uuid,
    owner_id: Uuid,
    folder_id: Option<Uuid>,
    title: String,
    description: String,
    max_files: i32,
    max_file_bytes: i64,
    max_total_bytes: i64,
    received_files: i32,
    received_bytes: i64,
    expires_at: chrono::DateTime<chrono::Utc>,
}
async fn collection_request(app: &App, h: &HeaderMap, id: Uuid) -> Result<CollectionRequest> {
    if !Policy::load(app).await?.upload_requests {
        return Err(Error::missing());
    }
    let key = h
        .get("x-luma-request-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.len() <= 128)
        .ok_or_else(Error::missing)?;
    sqlx::query_as("SELECT r.* FROM upload_requests r JOIN users u ON u.id=r.owner_id JOIN roles role ON role.name=u.role WHERE r.id=$1 AND r.key_hash=$2 AND r.revoked_at IS NULL AND r.expires_at>now() AND NOT u.disabled AND u.approved AND u.email_verified AND ('*'=ANY(role.permissions) OR 'upload'=ANY(role.permissions))").bind(id).bind(hash(key)).fetch_optional(&app.db).await?.ok_or_else(Error::missing)
}
pub async fn request_info(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let r = collection_request(&app, &h, id).await?;
    let maximum = upload_ceiling(&app, &Policy::load(&app).await?, r.max_file_bytes);
    Ok(Json(
        json!({"id":r.id,"title":r.title,"description":r.description,"max_files":r.max_files,"max_file_bytes":maximum,"max_total_bytes":r.max_total_bytes,"received_files":r.received_files,"received_bytes":r.received_bytes,"expires_at":r.expires_at}),
    ))
}
async fn anonymous_rate(
    app: &App,
    h: &HeaderMap,
    peer: SocketAddr,
    kind: &str,
    limit: i64,
) -> Result<()> {
    auth::csrf(app, h)?;
    let key = app.analytics.rate_key(peer.ip(), h);
    auth::rate(app, &format!("public-{kind}:{key}"), limit, 3600).await
}
async fn incoming(
    app: &App,
    mut multipart: Multipart,
    maximum: i64,
) -> Result<(uploads::TempFile, String)> {
    use tokio::io::AsyncWriteExt;
    let file = uploads::TempFile::new(app);
    let mut output = tokio::fs::File::create(&file.0).await?;
    let mut name = None;
    let mut size = 0i64;
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| Error::bad("Invalid multipart upload."))?
    {
        if field.name() != Some("file") || name.is_some() {
            return Err(Error::bad("Send exactly one file field."));
        }
        name = Some(uploads::filename(field.file_name().unwrap_or("image")));
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| Error::bad("Upload was interrupted."))?
        {
            size += chunk.len() as i64;
            if size > maximum {
                return Err(Error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "The image exceeds this upload limit.".into(),
                ));
            }
            output.write_all(&chunk).await?;
        }
    }
    output.flush().await?;
    if size == 0 {
        return Err(Error::bad("Choose an image file."));
    }
    Ok((
        file,
        name.ok_or_else(|| Error::bad("Choose an image file."))?,
    ))
}
pub async fn collect(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    multipart: Multipart,
) -> Result<Json<Value>> {
    anonymous_rate(&app, &h, peer, "collect", 60).await?;
    let r = collection_request(&app, &h, id).await?;
    let _permit = tokio::time::timeout(std::time::Duration::from_secs(5), app.upload.acquire())
        .await
        .map_err(|_| {
            Error(
                StatusCode::TOO_MANY_REQUESTS,
                "Upload capacity is busy.".into(),
            )
        })?
        .map_err(Error::internal)?;
    if r.received_files >= r.max_files || r.received_bytes >= r.max_total_bytes {
        return Err(Error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "This request is full.".into(),
        ));
    }
    let (file, name) = incoming(
        &app,
        multipart,
        upload_ceiling(&app, &Policy::load(&app).await?, r.max_file_bytes),
    )
    .await?;
    let options = uploads::Options {
        folder: r.folder_id,
        use_folder_defaults: false,
        ..Default::default()
    };
    let result = media::ingest_with_access(
        &app,
        r.owner_id,
        &name,
        &file.0,
        options,
        "request",
        None,
        None,
        IngestAccess::Request(id),
    )
    .await?;
    Ok(Json(
        json!({"success":true,"filename":result["filename"],"size":result["size"],"message":"Received privately by the request owner."}),
    ))
}
pub async fn guest_info(State(app): State<App>) -> Result<Json<Value>> {
    let p = Policy::load(&app).await?;
    guest_owner(&app, &p).await?;
    Ok(Json(
        json!({"max_file_bytes":upload_ceiling(&app,&p,p.guest_max_bytes),"expires_hours":24,"visibility":"unlisted"}),
    ))
}
async fn guest_owner(app: &App, p: &Policy) -> Result<Uuid> {
    if !p.guest_uploads {
        return Err(Error::missing());
    }
    let owner = p.guest_owner.ok_or_else(Error::missing)?;
    let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users u JOIN roles r ON r.name=u.role WHERE u.id=$1 AND NOT u.disabled AND u.approved AND u.email_verified AND ('*'=ANY(r.permissions) OR 'upload'=ANY(r.permissions)))").bind(owner).fetch_one(&app.db).await?;
    if !active {
        return Err(Error::missing());
    }
    Ok(owner)
}
fn upload_ceiling(app: &App, p: &Policy, configured: i64) -> i64 {
    configured
        .min(app.config.uploads.max_file_bytes)
        .min(if p.max_upload_bytes > 0 {
            p.max_upload_bytes
        } else {
            i64::MAX
        })
}
pub async fn guest(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    multipart: Multipart,
) -> Result<Json<Value>> {
    anonymous_rate(&app, &h, peer, "guest", 3).await?;
    auth::rate(&app, "public-guest-instance", 60, 3600).await?;
    let p = Policy::load(&app).await?;
    let owner = guest_owner(&app, &p).await?;
    let _permit = tokio::time::timeout(std::time::Duration::from_secs(5), app.upload.acquire())
        .await
        .map_err(|_| {
            Error(
                StatusCode::TOO_MANY_REQUESTS,
                "Upload capacity is busy.".into(),
            )
        })?
        .map_err(Error::internal)?;
    let (file, name) =
        incoming(&app, multipart, upload_ceiling(&app, &p, p.guest_max_bytes)).await?;
    let key = token();
    let options = uploads::Options {
        visibility: "unlisted".into(),
        expires_hours: Some(24),
        use_folder_defaults: false,
        ..Default::default()
    };
    let mut result = media::ingest_with_access(
        &app,
        owner,
        &name,
        &file.0,
        options,
        "guest",
        None,
        None,
        IngestAccess::Guest(hash(&key)),
    )
    .await?;
    result["delete_key"] = json!(key);
    result["expires_hours"] = json!(24);
    Ok(Json(result))
}
pub async fn delete_guest(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    auth::csrf(&app, &h)?;
    let key = h
        .get("x-luma-delete-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.len() <= 128)
        .ok_or_else(Error::missing)?;
    let owner:Option<Uuid>=sqlx::query_scalar("SELECT i.owner_id FROM images i JOIN guest_uploads g ON g.image_id=i.id WHERE i.id=$1 AND g.delete_hash=$2").bind(&id).bind(hash(key)).fetch_optional(&app.db).await?;
    let owner = owner.ok_or_else(Error::missing)?;
    auth::rate(&app, &format!("guest-delete:{id}"), 10, 60).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    let changed = sqlx::query(
        "UPDATE images SET deleted_at=now() WHERE id=$1 AND owner_id=$2 AND deleted_at IS NULL",
    )
    .bind(&id)
    .bind(owner)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Ok(Json(json!({"success":true})));
    }
    sqlx::query("INSERT INTO events(owner_id,image_id,kind,detail) VALUES($1,$2,'trash','Guest deleted their temporary upload')").bind(owner).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
pub enum IngestAccess {
    Account,
    Request(Uuid),
    Guest(String),
}
pub async fn admit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    owner: Uuid,
    size: i64,
    policy: &Policy,
    access: &IngestAccess,
) -> Result<()> {
    match access {
        IngestAccess::Account => (),
        IngestAccess::Request(id) => {
            if !policy.upload_requests {
                return Err(Error::missing());
            }
            let changed=sqlx::query("UPDATE upload_requests SET received_files=received_files+1,received_bytes=received_bytes+$1 WHERE id=$2 AND owner_id=$3 AND revoked_at IS NULL AND expires_at>now() AND received_files<max_files AND received_bytes+$1<=max_total_bytes").bind(size).bind(id).bind(owner).execute(&mut **tx).await?;
            if changed.rows_affected() == 0 {
                return Err(Error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "This request expired, was revoked or reached its collection limit.".into(),
                ));
            }
        }
        IngestAccess::Guest(_) => {
            if !policy.guest_uploads || policy.guest_owner != Some(owner) {
                return Err(Error::missing());
            }
            let count:i64=sqlx::query_scalar("SELECT count(*) FROM guest_uploads g JOIN images i ON i.id=g.image_id WHERE i.owner_id=$1 AND g.created_at>=date_trunc('day',now())").bind(owner).fetch_one(&mut **tx).await?;
            if count >= i64::from(policy.guest_daily_limit) {
                return Err(Error(
                    StatusCode::TOO_MANY_REQUESTS,
                    "The daily guest upload allowance is full.".into(),
                ));
            }
        }
    };
    Ok(())
}
pub async fn record(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
    access: &IngestAccess,
) -> Result<()> {
    match access {
        IngestAccess::Account => (),
        IngestAccess::Request(request) => {
            sqlx::query("UPDATE images SET upload_request_id=$1 WHERE id=$2")
                .bind(request)
                .bind(id)
                .execute(&mut **tx)
                .await?;
        }
        IngestAccess::Guest(key) => {
            sqlx::query("INSERT INTO guest_uploads(image_id,delete_hash) VALUES($1,$2)")
                .bind(id)
                .bind(key)
                .execute(&mut **tx)
                .await?;
        }
    }
    Ok(())
}
