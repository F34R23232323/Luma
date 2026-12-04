use crate::{
    auth,
    error::{Error, Result},
    media::{self, Image},
    processing::{self, Transform},
    state::{hash, App},
    uploads::TempFile,
};
use axum::{
    extract::{Multipart, Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use object_store::ObjectStoreExt;
use serde::Serialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
pub struct Version {
    pub id: Uuid,
    pub image_id: String,
    pub label: String,
    pub filename: String,
    #[serde(skip)]
    pub storage_key: String,
    pub sha256: String,
    pub extension: String,
    pub mime: String,
    pub size: i64,
    pub width: i32,
    pub height: i32,
    pub frames: i32,
    pub metadata: Value,
    pub created_at: chrono::DateTime<chrono::Utc>,
}
pub async fn list(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    media::own(&app, u.id, &id).await?;
    let rows = sqlx::query_as::<_, Version>(
        "SELECT * FROM image_versions WHERE image_id=$1 AND owner_id=$2 ORDER BY created_at DESC",
    )
    .bind(id)
    .bind(u.id)
    .fetch_all(&app.db)
    .await?;
    Ok(Json(json!(rows)))
}
pub async fn resolve(app: &App, mut image: Image, id: Option<Uuid>) -> Result<Image> {
    if let Some(id) = id {
        let v = sqlx::query_as::<_, Version>(
            "SELECT * FROM image_versions WHERE id=$1 AND image_id=$2 AND owner_id=$3",
        )
        .bind(id)
        .bind(&image.id)
        .bind(image.owner_id)
        .fetch_optional(&app.db)
        .await?
        .ok_or_else(Error::missing)?;
        image.storage_key = v.storage_key;
        image.sha256 = v.sha256;
        image.size = v.size;
        image.width = v.width;
        image.height = v.height;
        image.frames = v.frames;
        image.extension = v.extension;
        image.mime = v.mime;
        image.filename = v.filename.clone();
        image.original_filename = v.filename;
        image.metadata = v.metadata;
    }
    Ok(image)
}
pub async fn create(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    mut body: Multipart,
) -> Result<Json<Value>> {
    use tokio::io::AsyncWriteExt;
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "upload").await?;
    let parent = media::own(&app, u.id, &id).await?;
    if parent.moderation_blocked
        || parent.deleted_at.is_some()
        || parent.expires_at.is_some_and(|d| d <= chrono::Utc::now())
    {
        return Err(Error::bad("Restore this image before adding a version."));
    }
    auth::rate(&app, &format!("versions:{}", u.id), 30, 60).await?;
    let _permit = app.upload.clone().try_acquire_owned().map_err(|_| {
        Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Upload capacity is busy. Retry shortly.".into(),
        )
    })?;
    let input = TempFile::new(&app);
    let mut filename = None;
    let mut label = String::new();
    while let Some(mut field) = body
        .next_field()
        .await
        .map_err(|_| Error::bad("Invalid version upload."))?
    {
        if field.name() == Some("label") {
            let mut bytes = Vec::new();
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|_| Error::bad("Version label was interrupted."))?
            {
                if bytes.len() + chunk.len() > 80 {
                    return Err(Error::bad("Version labels are limited to 80 characters."));
                }
                bytes.extend_from_slice(&chunk);
            }
            label = String::from_utf8(bytes).map_err(|_| Error::bad("Invalid version label."))?;
            if label.chars().any(char::is_control) {
                return Err(Error::bad("Invalid version label."));
            }
            continue;
        }
        if field.name() != Some("file") {
            continue;
        }
        if filename.is_some() {
            return Err(Error::bad("Send one file per version."));
        }
        filename = Some(crate::uploads::filename(
            field.file_name().unwrap_or("version.png"),
        ));
        let mut output = tokio::fs::File::create(&input.0).await?;
        let mut size = 0usize;
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| Error::bad("Version upload was interrupted."))?
        {
            size += chunk.len();
            if size > app.config.uploads.max_file_bytes as usize {
                return Err(Error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Version exceeds the upload limit.".into(),
                ));
            }
            output.write_all(&chunk).await?;
        }
        if size == 0 {
            return Err(Error::bad("Choose a non-empty image."));
        }
        output.sync_all().await?;
    }
    let filename = filename.ok_or_else(|| Error::bad("Choose an image file."))?;
    let policy = crate::operations::upload_check(&app, u.id, &input.0).await?;
    let output = TempFile::new(&app);
    let mut meta =
        processing::process(&app, &input.0, &output.0, &Transform::default(), true).await?;
    meta.metadata["exif"] = json!({});
    let bytes = tokio::fs::read(&output.0).await?;
    let sha = hash(&bytes);
    let key = crate::storage::key(&app, u.id, &sha, &meta.extension);
    let version = Uuid::new_v4();
    let mut tx = app.db.begin().await?;
    let quota:i64=sqlx::query_scalar("SELECT quota FROM users WHERE id=$1 AND NOT disabled AND approved AND email_verified FOR UPDATE").bind(u.id).fetch_one(&mut *tx).await?;
    let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM images WHERE id=$1 AND owner_id=$2 AND deleted_at IS NULL AND (expires_at IS NULL OR expires_at>now()))").bind(&id).bind(u.id).fetch_one(&mut *tx).await?;
    if !exists {
        return Err(Error::missing());
    }
    let removed: bool = sqlx::query_scalar("SELECT metadata_removed FROM images WHERE id=$1")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    if removed {
        meta.metadata = json!({});
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM image_versions WHERE image_id=$1")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    if count >= 100 {
        return Err(Error::bad(
            "An image can retain up to 100 versions. Remove an old version first.",
        ));
    }
    let used:i64=sqlx::query_scalar("SELECT ((SELECT COALESCE(sum(size),0) FROM images WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM image_versions WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM files WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM upload_sessions WHERE owner_id=$1 AND result IS NULL AND expires_at>now()))::bigint").bind(u.id).fetch_one(&mut *tx).await?;
    if used + meta.size as i64 > quota {
        return Err(Error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "This version exceeds your remaining storage quota.".into(),
        ));
    }
    crate::operations::count_upload(&mut tx, u.id, &policy).await?;
    app.store
        .put(&object_store::path::Path::from(key.clone()), bytes.into())
        .await?;
    sqlx::query("INSERT INTO image_versions(id,image_id,owner_id,label,filename,storage_key,sha256,extension,mime,size,width,height,frames,metadata) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)").bind(version).bind(&id).bind(u.id).bind(label.trim()).bind(filename).bind(&key).bind(sha).bind(&meta.extension).bind(processing::mime(&meta.extension)).bind(meta.size as i64).bind(meta.width as i32).bind(meta.height as i32).bind(meta.frames as i32).bind(meta.metadata).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM garbage_objects WHERE storage_key=$1")
        .bind(key)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.event(
        u.id,
        Some(&id),
        "edit",
        "Saved an image version",
        meta.size as i64,
    )
    .await;
    Ok(Json(
        json!({"success":true,"id":version,"image_id":id,"url":format!("{}/i/{}.{}?version={}",app.public_url,id,meta.extension,version)}),
    ))
}
pub async fn remove(
    State(app): State<App>,
    h: HeaderMap,
    Path((image, id)): Path<(String, Uuid)>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    media::own(&app, u.id, &image).await?;
    sqlx::query("DELETE FROM image_versions WHERE id=$1 AND image_id=$2 AND owner_id=$3")
        .bind(id)
        .bind(&image)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    app.event(u.id, Some(&image), "edit", "Deleted an image version", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
