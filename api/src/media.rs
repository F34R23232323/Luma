use crate::{
    auth,
    error::{Error, Result},
    processing::{self, Transform},
    state::{hash, token, App},
};
use axum::{
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use object_store::ObjectStoreExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Image {
    pub id: String,
    pub custom_slug: Option<String>,
    pub owner_id: Uuid,
    pub folder_id: Option<Uuid>,
    pub title: String,
    pub filename: String,
    pub original_filename: String,
    pub metadata_removed: bool,
    pub rating: i16,
    pub pinned: bool,
    pub metadata: Value,
    pub palette: Vec<i32>,
    pub perceptual_hash: Option<i64>,
    pub description: String,
    pub extension: String,
    pub mime: String,
    pub size: i64,
    pub width: i32,
    pub height: i32,
    #[serde(skip)]
    pub storage_key: String,
    pub sha256: String,
    pub visibility: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub source: String,
    pub frames: i32,
    pub views: i64,
    pub downloads: i64,
    pub expires_at: Option<DateTime<Utc>>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub moderation_blocked: bool,
    pub comments_enabled: bool,
    pub explore: bool,
}
pub async fn own(app: &App, owner: Uuid, id: &str) -> Result<Image> {
    sqlx::query_as::<_, Image>("SELECT * FROM images WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(owner)
        .fetch_optional(&app.db)
        .await?
        .ok_or_else(Error::missing)
}
pub async fn authorize(
    app: &App,
    h: &HeaderMap,
    id: &str,
    share: Option<&str>,
    album: Option<&str>,
) -> Result<Image> {
    let im=sqlx::query_as::<_,Image>("SELECT i.* FROM images i JOIN users u ON u.id=i.owner_id WHERE i.id=$1 AND NOT i.moderation_blocked AND i.deleted_at IS NULL AND (i.expires_at IS NULL OR i.expires_at>now()) AND NOT u.disabled AND u.approved AND u.email_verified").bind(id).fetch_optional(&app.db).await?.ok_or_else(Error::missing)?;
    if let Some(raw) = share {
        crate::sharing::access(app, h, &im, raw).await?;
        return Ok(im);
    }
    if let Some(alias) = album {
        crate::albums::access(app, h, &im, alias).await?;
        return Ok(im);
    }
    if im.visibility == "public" || im.visibility == "unlisted" {
        return Ok(im);
    }
    if let Ok(u) = auth::user(app, h).await {
        if u.permissions.iter().any(|v| v == "*" || v == "library")
            && (u.id == im.owner_id
                || crate::spaces::folder_access(app, u.id, im.folder_id).await?)
        {
            return Ok(im);
        }
    }
    Err(Error::missing())
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Listing {
    pub q: String,
    pub folder: Option<Uuid>,
    pub unfiled: bool,
    pub collection: Option<Uuid>,
    pub favorite: bool,
    pub trash: bool,
    pub sort: String,
    pub format: String,
    pub visibility: String,
    pub source: String,
    pub page: i64,
    pub limit: i64,
    pub tag: String,
    pub pinned: bool,
    pub duplicates: bool,
    pub rating: Option<i16>,
    pub min_size: Option<i64>,
    pub max_size: Option<i64>,
    pub min_width: Option<i32>,
    pub max_width: Option<i32>,
    pub min_height: Option<i32>,
    pub max_height: Option<i32>,
    pub after: String,
    pub recent_days: Option<i32>,
    pub before: String,
    pub color: String,
    pub similar: Option<String>,
    pub distance: Option<i32>,
}
pub async fn list(
    State(app): State<App>,
    h: HeaderMap,
    Query(q): Query<Listing>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    crate::library::list(&app, u.id, q).await
}

pub async fn get(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Image>> {
    let u = auth::user(&app, &h).await?;
    Ok(Json(own(&app, u.id, &id).await?))
}
#[derive(Deserialize, Default)]
pub struct UploadQuery {
    pub folder: Option<Uuid>,
    pub collection: Option<Uuid>,
    pub visibility: Option<String>,
}
pub async fn folder_owned(app: &App, owner: Uuid, id: Option<Uuid>) -> Result<()> {
    if let Some(id) = id {
        let ok: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM folders WHERE id=$1 AND owner_id=$2)")
                .bind(id)
                .bind(owner)
                .fetch_one(&app.db)
                .await?;
        if !ok {
            return Err(Error::missing());
        }
    }
    Ok(())
}
pub async fn collection_owned(app: &App, owner: Uuid, id: Option<Uuid>) -> Result<()> {
    if let Some(id) = id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM collections WHERE id=$1 AND owner_id=$2)",
        )
        .bind(id)
        .bind(owner)
        .fetch_one(&app.db)
        .await?;
        if !ok {
            return Err(Error::missing());
        }
    }
    Ok(())
}
pub fn visibility(v: &str) -> Result<()> {
    if !["public", "unlisted", "private"].contains(&v) {
        return Err(Error::bad("Choose public, unlisted or private visibility."));
    }
    Ok(())
}
pub async fn upload(
    State(app): State<App>,
    h: HeaderMap,
    Query(q): Query<UploadQuery>,
    mut multipart: Multipart,
) -> Result<Json<Value>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let started = std::time::Instant::now();
    let _permit = tokio::time::timeout(std::time::Duration::from_secs(5), app.upload.acquire())
        .await
        .map_err(|_| {
            Error(
                StatusCode::TOO_MANY_REQUESTS,
                "Upload capacity is busy. Retry shortly.".into(),
            )
        })?
        .map_err(Error::internal)?;
    let mut uploader = None;
    let upload_policy = crate::identity::Policy::load(&app).await?;
    let mut metadata = std::collections::BTreeMap::<String, String>::new();
    let (owner, mut options, source, profile, max_size) = if let Some(raw) = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|v| !v.starts_with("luma_pat_"))
    {
        let p=sqlx::query_as::<_,crate::organization::Profile>("SELECT p.* FROM profiles p JOIN users u ON u.id=p.owner_id WHERE p.token_hash=$1 AND p.revoked_at IS NULL AND NOT u.disabled AND u.approved AND u.email_verified AND EXISTS(SELECT 1 FROM roles WHERE name=u.role AND ('*'=ANY(permissions) OR 'upload'=ANY(permissions)))").bind(hash(raw)).fetch_optional(&app.db).await?.ok_or_else(auth_error)?;
        auth::rate(
            &app,
            &format!("upload-profile:{}", p.id),
            upload_policy.uploads_per_minute,
            60,
        )
        .await?;
        let extras: crate::sharex::ProfileOptions =
            serde_json::from_value(p.options.clone()).map_err(Error::internal)?;
        let mut options = extras.upload;
        uploader = Some(p.clone());
        options.folder = p.folder_id;
        options.collection = p.collection_id;
        options.visibility = p.visibility;
        options.tags = p.tags;
        options.expires_hours = p.expires_hours;
        (
            p.owner_id,
            options,
            "ShareX",
            Some(p.id),
            p.max_size.min(app.config.uploads.max_file_bytes),
        )
    } else {
        let u = auth::write_user(&app, &h).await?;
        crate::identity::permission(&app, &u, "upload").await?;
        auth::rate(
            &app,
            &format!("upload:{}", u.id),
            upload_policy.uploads_per_minute,
            60,
        )
        .await?;
        let mut options = crate::uploads::defaults(&app, &u).await?;
        if let Some(f) = q.folder {
            options.folder = Some(f);
        }
        if let Some(c) = q.collection {
            options.collection = Some(c);
        }
        if let Some(v) = q.visibility {
            options.visibility = v;
        }
        (
            u.id,
            options,
            if crate::identity::bearer(&h).is_some() {
                "API"
            } else {
                "Web"
            },
            None,
            app.config.uploads.max_file_bytes,
        )
    };
    let max_size = if upload_policy.max_upload_bytes > 0 {
        max_size.min(upload_policy.max_upload_bytes)
    } else {
        max_size
    };
    options.validate(&app, owner).await?;
    let input = crate::uploads::TempFile::new(&app);
    let mut received = None;
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| Error::bad("Invalid multipart body."))?
    {
        if field.name() == Some("metadata") {
            let mut data = Vec::new();
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|_| Error::bad("Invalid upload metadata."))?
            {
                if data.len() + chunk.len() > 4096 {
                    return Err(Error::bad("Upload metadata is too large."));
                }
                data.extend_from_slice(&chunk);
            }
            metadata = serde_json::from_slice(&data).map_err(|_| {
                Error::bad("Upload metadata must be a JSON object containing strings.")
            })?;
            if metadata.len() > 10 || metadata.iter().any(|(k, v)| k.len() > 40 || v.len() > 256) {
                return Err(Error::bad("Upload metadata exceeds the limit."));
            }
            continue;
        }
        if field.name() != Some("file") {
            continue;
        }
        if received.is_some() {
            return Err(Error::bad("Send one file per request."));
        }
        let filename = crate::uploads::filename(field.file_name().unwrap_or("image.png"));
        let mut file = tokio::fs::File::create(&input.0).await?;
        let mut size = 0;
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| Error::bad("Upload was interrupted."))?
        {
            size += chunk.len();
            if size > max_size as usize {
                return Err(Error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "This image exceeds the upload limit.".into(),
                ));
            }
            file.write_all(&chunk).await?;
        }
        if size == 0 {
            return Err(Error::bad("The image is empty."));
        }
        file.flush().await?;
        received = Some(filename);
    }
    let filename = received.ok_or_else(|| Error::bad("Use the multipart field named file."))?;
    let extras = if let Some(p) = &uploader {
        Some(crate::sharex::route(&app, p, &filename, &input.0, &metadata, &mut options).await?)
    } else {
        None
    };
    let converted = crate::uploads::TempFile::new(&app);
    let mut header = [0u8; 12];
    let header_len = tokio::fs::File::open(&input.0)
        .await?
        .read(&mut header)
        .await?;
    let is_recording = extras.is_some() && header_len == 12 && &header[4..8] == b"ftyp";
    let conversion_started = std::time::Instant::now();
    if is_recording {
        // Scan the original container before FFprobe/FFmpeg ever parse it. Ingest
        // applies the regular rate, policy, quota and scanner checks to the GIF.
        crate::scanner::scan(&app, &input.0).await?;
        crate::video::convert(
            &app,
            &input.0,
            &converted.0,
            &extras.as_ref().unwrap().video_gif,
            max_size as u64,
        )
        .await?;
        options.folder =
            crate::uploads::route_path(&app, owner, options.folder, &options.relative_path).await?;
        options.relative_path.clear();
        let requested_expiry = options.expires_hours;
        options = crate::spaces::folder_defaults(&app, owner, options.folder, options).await?;
        crate::sharex::apply_profile_expiry(&mut options, source, profile, requested_expiry);
        options.relative_path.clear();
        options.use_folder_defaults = false;
        options.format = "gif".into();
    }
    let conversion_ms = if is_recording {
        conversion_started.elapsed().as_millis()
    } else {
        0
    };
    let ingest_started = std::time::Instant::now();
    let mut result = ingest(
        &app,
        owner,
        &filename,
        if is_recording { &converted.0 } else { &input.0 },
        options,
        source,
        profile,
        None,
    )
    .await?;
    result["direct_url"] = result["url"].clone();
    if let Some(extra) = extras {
        crate::domains::profile_urls(&app, &extra, &mut result).await?;
    }
    result["timings"] = json!({"conversion_ms":conversion_ms,"ingest_ms":ingest_started.elapsed().as_millis(),"total_ms":started.elapsed().as_millis()});
    Ok(Json(result))
}
pub async fn ingest(
    app: &App,
    owner: Uuid,
    original_filename: &str,
    input: &std::path::Path,
    options: crate::uploads::Options,
    source: &str,
    profile: Option<Uuid>,
    resumed: Option<Uuid>,
) -> Result<Value> {
    ingest_with_access(
        app,
        owner,
        original_filename,
        input,
        options,
        source,
        profile,
        resumed,
        crate::community::IngestAccess::Account,
    )
    .await
}
pub async fn ingest_with_access(
    app: &App,
    owner: Uuid,
    original_filename: &str,
    input: &std::path::Path,
    options: crate::uploads::Options,
    source: &str,
    profile: Option<Uuid>,
    resumed: Option<Uuid>,
    access: crate::community::IngestAccess,
) -> Result<Value> {
    let policy = crate::operations::upload_check(app, owner, input).await?;
    options.validate(app, owner).await?;
    let folder =
        crate::uploads::route_path(app, owner, options.folder, &options.relative_path).await?;
    let requested_expiry = options.expires_hours;
    let mut options = crate::spaces::folder_defaults(app, owner, folder, options).await?;
    crate::sharex::apply_profile_expiry(&mut options, source, profile, requested_expiry);
    let id = token()[..24].to_owned();
    let output = crate::uploads::TempFile::new(app);
    let mut meta = processing::process(app, input, &output.0, &options.transform(), true)
        .await
        .map_err(|e| Error(StatusCode::UNSUPPORTED_MEDIA_TYPE, e.1))?;
    if !options.retain_metadata {
        meta.metadata["exif"] = json!({});
    }
    if !policy.perceptual_hashing {
        meta.perceptual_hash = None;
        meta.metadata
            .as_object_mut()
            .map(|v| v.remove("perceptual_hash"));
    }
    let clean = tokio::fs::read(&output.0).await?;
    let filename = options.filename(original_filename, &id, &meta.extension);
    let sha = hash(&clean);
    let key = crate::storage::key(app, owner, &sha, &meta.extension);
    let mut tx = app.db.begin().await?;
    if let Some(session_id) = resumed {
        let state: Option<(Option<Value>,)> = sqlx::query_as("SELECT result FROM upload_sessions WHERE id=$1 AND owner_id=$2 AND size=offset_bytes AND expires_at>now() FOR UPDATE").bind(session_id).bind(owner).fetch_optional(&mut *tx).await?;
        match state {
            Some((Some(result),)) => return Ok(result),
            Some((None,)) => {}
            None => return Err(Error::missing()),
        }
    }
    let quota: i64 = sqlx::query_scalar("SELECT quota FROM users WHERE id=$1 AND NOT disabled AND approved AND email_verified AND EXISTS(SELECT 1 FROM roles WHERE name=users.role AND ('*'=ANY(permissions) OR 'upload'=ANY(permissions))) FOR UPDATE")
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await?.ok_or_else(Error::missing)?;
    let used: i64 =
        sqlx::query_scalar("SELECT ((SELECT COALESCE(sum(size),0) FROM images WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM image_versions WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM files WHERE owner_id=$1))::bigint")
            .bind(owner)
            .fetch_one(&mut *tx)
            .await?;
    if options.duplicates != "keep" {
        let existing: Option<Image> = sqlx::query_as("SELECT * FROM images WHERE owner_id=$1 AND sha256=$2 AND NOT moderation_blocked AND deleted_at IS NULL AND (expires_at IS NULL OR expires_at>now()) ORDER BY created_at LIMIT 1").bind(owner).bind(&sha).fetch_optional(&mut *tx).await?;
        if let Some(im) = existing {
            if options.duplicates == "reject" {
                return Err(Error(
                    StatusCode::CONFLICT,
                    "An identical image is already in your library.".into(),
                ));
            }
            let mut result = upload_response(app, &im, None);
            result["duplicate"] = json!(true);
            if let Some(session_id) = resumed {
                sqlx::query("UPDATE upload_sessions SET result=$1 WHERE id=$2")
                    .bind(&result)
                    .bind(session_id)
                    .execute(&mut *tx)
                    .await?;
            }
            tx.commit().await?;
            return Ok(result);
        }
    }
    let reserved:i64=sqlx::query_scalar("SELECT COALESCE(sum(size),0)::bigint FROM upload_sessions WHERE owner_id=$1 AND result IS NULL AND expires_at>now() AND id IS DISTINCT FROM $2").bind(owner).bind(resumed).fetch_one(&mut *tx).await?;
    if used + reserved + meta.size as i64 > quota {
        return Err(Error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Your storage quota has been reached. Empty trash or increase your quota.".into(),
        ));
    }
    crate::operations::count_upload(&mut tx, owner, &policy).await?;
    crate::community::admit(
        &mut tx,
        owner,
        meta.size as i64,
        &crate::identity::Policy::load(app).await?,
        &access,
    )
    .await?;
    app.store
        .put(&object_store::path::Path::from(key.clone()), clean.into())
        .await?;
    let title = filename
        .rsplit_once('.')
        .map(|p| p.0)
        .unwrap_or(&filename)
        .to_owned();
    sqlx::query("INSERT INTO images(id,owner_id,folder_id,title,filename,extension,mime,size,width,height,storage_key,sha256,visibility,tags,source,frames,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16, CASE WHEN $17::integer IS NULL THEN NULL ELSE now()+$17*interval '1 hour' END)")
 .bind(&id).bind(owner).bind(folder).bind(&title).bind(&filename).bind(&meta.extension).bind(processing::mime(&meta.extension)).bind(meta.size as i64).bind(meta.width as i32).bind(meta.height as i32).bind(key).bind(sha).bind(&options.visibility).bind(&options.tags).bind(source).bind(meta.frames as i32).bind(options.expires_hours).execute(&mut *tx).await?;
    sqlx::query("UPDATE images SET original_filename=$1,metadata=$2,palette=$3,perceptual_hash=$4 WHERE id=$5").bind(crate::uploads::filename(original_filename)).bind(&meta.metadata).bind(&meta.palette).bind(meta.perceptual_hash).bind(&id).execute(&mut *tx).await?;
    if policy.ocr && meta.frames == 1 {
        sqlx::query("INSERT INTO jobs(image_id,kind) VALUES($1,'ocr')")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(c) = options.collection {
        sqlx::query("INSERT INTO collection_images(collection_id,image_id) VALUES($1,$2)")
            .bind(c)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(p) = profile {
        sqlx::query(
            "UPDATE profiles SET last_used_at=now(),upload_count=upload_count+1 WHERE id=$1",
        )
        .bind(p)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("INSERT INTO jobs(image_id,kind) VALUES($1,'thumbnail')")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    let im = sqlx::query_as::<_, Image>("SELECT * FROM images WHERE id=$1")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    let folder_name: Option<String> = if let Some(f) = folder {
        sqlx::query_scalar("SELECT name FROM folders WHERE id=$1")
            .bind(f)
            .fetch_optional(&mut *tx)
            .await?
    } else {
        None
    };
    let result = upload_response(app, &im, folder_name);
    crate::community::record(&mut tx, &id, &access).await?;
    if let Some(session_id) = resumed {
        sqlx::query("UPDATE upload_sessions SET result=$1 WHERE id=$2")
            .bind(&result)
            .bind(session_id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE images SET upload_profile_id=$1 WHERE id=$2")
        .bind(profile)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO events(owner_id,image_id,kind,detail,bytes) VALUES($1,$2,'upload',$3,$4)",
    )
    .bind(owner)
    .bind(&id)
    .bind(&filename)
    .bind(meta.size as i64)
    .execute(&mut *tx)
    .await?;
    if used + meta.size as i64 >= quota * 8 / 10 {
        let warned = sqlx::query(
            "INSERT INTO quota_notifications(owner_id) VALUES($1) ON CONFLICT DO NOTHING",
        )
        .bind(owner)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            > 0;
        if warned {
            sqlx::query("INSERT INTO events(owner_id,kind,detail,bytes) VALUES($1,'quota','Your library uses at least 80% of its storage quota.',$2)").bind(owner).bind(used+meta.size as i64).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(result)
}
pub fn upload_response(app: &App, im: &Image, folder: Option<String>) -> Value {
    json!({"success":true,"id":im.id,"url":format!("{}/i/{}.{}",app.public_url,im.custom_slug.as_deref().unwrap_or(&im.id),im.extension),"viewer_url":format!("{}/view/{}",app.public_url,im.id),"thumbnail_url":format!("{}/t/{}.webp",app.public_url,im.id),"deletion_url":null,"filename":im.filename,"folder":folder,"size":im.size,"width":im.width,"height":im.height})
}
fn auth_error() -> Error {
    Error(
        StatusCode::UNAUTHORIZED,
        "This upload token is invalid or revoked.".into(),
    )
}
#[derive(Deserialize)]
pub struct ImagePatch {
    pub custom_slug: Option<String>,
    pub filename: Option<String>,
    pub clear_metadata: Option<bool>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub visibility: Option<String>,
    pub favorite: Option<bool>,
    pub rating: Option<i16>,
    pub pinned: Option<bool>,
    pub folder_id: Option<Uuid>,
    pub clear_folder: Option<bool>,
    pub restore: Option<bool>,
    pub comments_enabled: Option<bool>,
    pub explore: Option<bool>,
}
fn is_image_id(value: &str) -> bool {
    value.len() == 24 && value.bytes().all(|c| c.is_ascii_hexdigit())
}
fn normalize_image_slug(value: &str) -> Result<Option<String>> {
    let value = value.trim().to_ascii_lowercase();
    if value.is_empty() {
        return Ok(None);
    }
    if value.len() > 80
        || !value.as_bytes()[0].is_ascii_alphanumeric()
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        || is_image_id(&value)
    {
        return Err(Error::bad("Use 1–80 letters, numbers, hyphens or underscores, starting with a letter or number. Image IDs are reserved."));
    }
    Ok(Some(value))
}
#[cfg(test)]
mod slug_tests {
    use super::*;

    #[test]
    fn slugs_are_normalized_clearable_and_cannot_shadow_image_ids() {
        assert!(
            matches!(normalize_image_slug("  My-Art_2 "), Ok(Some(value)) if value == "my-art_2")
        );
        assert!(matches!(normalize_image_slug("  "), Ok(None)));
        for invalid in [
            "../art",
            "a/b",
            "a.png",
            "-art",
            "art name",
            "é",
            "0123456789abcdef01234567",
        ] {
            assert!(normalize_image_slug(invalid).is_err(), "{invalid}");
        }
        assert!(normalize_image_slug(&"a".repeat(80)).is_ok());
        assert!(normalize_image_slug(&"a".repeat(81)).is_err());
    }
}
pub async fn update(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(p): Json<ImagePatch>,
) -> Result<Json<Image>> {
    let u = auth::write_user(&app, &h).await?;
    let im = own(&app, u.id, &id).await?;
    let custom_slug = match p.custom_slug.as_deref() {
        Some(value) => normalize_image_slug(value)?,
        None => im.custom_slug.clone(),
    };
    if p.rating.is_some_and(|v| !(0..=5).contains(&v)) {
        return Err(Error::bad("Rate images from 0 to 5 stars."));
    }
    let filename = if let Some(value) = p.filename {
        if value.trim().is_empty()
            || value.len() > 180
            || value.chars().any(|c| c.is_control() || "/\\".contains(c))
        {
            return Err(Error::bad(
                "Use a filename of 1–180 characters without slashes.",
            ));
        }
        let clean = crate::uploads::filename(&value);
        let stem = clean.rsplit_once('.').map(|v| v.0).unwrap_or(&clean).trim();
        if stem.is_empty() || stem == "." || stem == ".." {
            return Err(Error::bad("Choose a valid filename."));
        }
        format!("{}.{}", stem, im.extension)
    } else {
        im.filename.clone()
    };
    let title = p.title.unwrap_or(im.title);
    let desc = p.description.unwrap_or(im.description);
    let tags = p.tags.unwrap_or(im.tags);
    let vis = p.visibility.unwrap_or(im.visibility);
    if title.trim().is_empty()
        || title.len() > 180
        || desc.len() > 4000
        || tags.len() > 30
        || tags.iter().any(|s| s.len() > 40)
    {
        return Err(Error::bad("Image details exceed the allowed length."));
    }
    visibility(&vis)?;
    if p.explore == Some(true) && vis != "public" {
        return Err(Error::bad("Only public images can be included in Explore."));
    }
    folder_owned(&app, u.id, p.folder_id).await?;
    let folder = if p.clear_folder.unwrap_or(false) {
        None
    } else {
        p.folder_id.or(im.folder_id)
    };
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(u.id)
        .fetch_one(&mut *tx)
        .await?;
    if p.custom_slug.is_some() {
        sqlx::query("UPDATE images SET custom_slug=$1 WHERE id=$2 AND owner_id=$3")
            .bind(&custom_slug)
            .bind(&id)
            .bind(u.id)
            .execute(&mut *tx)
            .await
            .map_err(|e| match &e {
                sqlx::Error::Database(db) if db.is_unique_violation() => Error(
                    StatusCode::CONFLICT,
                    "That image URL is already in use.".into(),
                ),
                _ => Error::from(e),
            })?;
    }
    sqlx::query("UPDATE images SET title=$1,description=$2,tags=$3,visibility=$4,favorite=$5,folder_id=$6,rating=$10,pinned=$11,comments_enabled=$12,explore=($13 AND $4='public'),deleted_at=CASE WHEN $7 THEN NULL ELSE deleted_at END,filename=$14,updated_at=now() WHERE id=$8 AND owner_id=$9").bind(title.trim()).bind(desc).bind(tags).bind(vis).bind(p.favorite.unwrap_or(im.favorite)).bind(folder).bind(p.restore.unwrap_or(false)).bind(&id).bind(u.id).bind(p.rating.unwrap_or(im.rating)).bind(p.pinned.unwrap_or(im.pinned)).bind(p.comments_enabled.unwrap_or(im.comments_enabled)).bind(p.explore.unwrap_or(im.explore)).bind(filename).execute(&mut *tx).await?;
    if p.clear_metadata == Some(true) {
        sqlx::query("UPDATE images SET metadata='{}',original_filename='',palette='{}',perceptual_hash=NULL,ocr_text='',metadata_removed=true WHERE id=$1 AND owner_id=$2").bind(&id).bind(u.id).execute(&mut *tx).await?;
        sqlx::query("UPDATE image_versions SET metadata='{}' WHERE image_id=$1 AND owner_id=$2")
            .bind(&id)
            .bind(u.id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    app.event(u.id, Some(&id), "update", "Image details updated", 0)
        .await;
    Ok(Json(own(&app, u.id, &id).await?))
}
pub async fn delete(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let im = own(&app, u.id, &id).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("UPDATE images SET deleted_at=now(),updated_at=now() WHERE id=$1 AND owner_id=$2")
        .bind(&id)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO events(owner_id,image_id,kind,detail) VALUES($1,$2,'trash',$3)")
        .bind(u.id)
        .bind(&id)
        .bind(&im.filename)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
pub async fn purge(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let result = sqlx::query("DELETE FROM images WHERE owner_id=$1 AND deleted_at IS NOT NULL")
        .bind(u.id)
        .execute(&app.db)
        .await?;
    app.event(u.id, None, "purge", "Emptied trash", 0).await;
    Ok(Json(json!({"success":true,"count":result.rows_affected()})))
}
pub async fn deliver(
    State(app): State<App>,
    h: HeaderMap,
    Path(file): Path<String>,
    Query(t): Query<Transform>,
) -> Result<Response> {
    deliver_inner(app, h, file, t, false).await
}
async fn deliver_inner(
    app: App,
    h: HeaderMap,
    file: String,
    mut t: Transform,
    thumbnail: bool,
) -> Result<Response> {
    let (requested_id, ext) = file.rsplit_once('.').ok_or_else(Error::missing)?;
    if !["png", "jpg", "webp", "gif"].contains(&ext) {
        return Err(Error::missing());
    }
    // Resolve aliases only on direct delivery. Authorization and analytics still
    // use the immutable image ID, including private, expired and trashed images.
    let id = if thumbnail || is_image_id(requested_id) {
        requested_id.to_owned()
    } else {
        sqlx::query_scalar::<_, String>("SELECT id FROM images WHERE custom_slug=$1")
            .bind(requested_id)
            .fetch_optional(&app.db)
            .await?
            .ok_or_else(Error::missing)?
    };
    let im = authorize(&app, &h, &id, t.share.as_deref(), t.album.as_deref()).await?;
    let im = crate::versions::resolve(&app, im, t.version).await?;
    t.format = Some(t.format.clone().unwrap_or(ext.into()));
    t.validate()?;
    t.normalize();
    let share = if let Some(raw) = t.share.as_deref() {
        Some(crate::sharing::access(&app, &h, &im, raw).await?)
    } else {
        None
    };
    if let Some(s) = &share {
        crate::sharing::prepare(s, &im, &mut t, thumbnail)?;
    }
    auth::rate(&app, &format!("delivery:{}", im.owner_id), 6000, 60).await?;
    let out_ext = t.format.as_deref().unwrap_or(ext);
    let original = t.is_original(&im.extension);
    let is_download = t.download.unwrap_or(false);
    let etag = format!(
        "\"{}\"",
        hash(format!("v3:{}:{}", im.sha256, serde_json::to_string(&t)?))
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        processing::mime(out_ext).parse().unwrap(),
    );
    headers.insert(
        header::CACHE_CONTROL,
        "private, no-cache, must-revalidate".parse().unwrap(),
    );
    headers.insert(header::ETAG, etag.parse().unwrap());
    headers.insert("x-content-type-options", "nosniff".parse().unwrap());
    headers.insert("referrer-policy", "no-referrer".parse().unwrap());
    if is_download {
        headers.insert(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}.{}\"", im.id, out_ext)
                .parse()
                .unwrap(),
        );
    }
    if h.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(&etag) {
        let mut response = (StatusCode::NOT_MODIFIED, headers).into_response();
        response
            .extensions_mut()
            .insert(crate::analytics::Delivery {
                owner: im.owner_id,
                image: im.id.clone(),
                folder: im.folder_id,
                kind: if thumbnail {
                    "thumbnail"
                } else if is_download {
                    "download"
                } else {
                    "direct"
                },
                bytes: 0,
                format: out_ext.into(),
                cache: "browser",
            });
        return Ok(response);
    }
    let (data, cache) = if original {
        (
            app.store
                .get(&object_store::path::Path::from(im.storage_key.clone()))
                .await?
                .bytes()
                .await?,
            "original",
        )
    } else {
        auth::rate(&app, &format!("transform:{}", im.owner_id), 120, 60).await?;
        processing::variant_with_cache(&app, &im.storage_key, &im.id, &t).await?
    };
    let observation = crate::analytics::Delivery {
        owner: im.owner_id,
        image: im.id.clone(),
        folder: im.folder_id,
        kind: if thumbnail {
            "thumbnail"
        } else if is_download {
            "download"
        } else {
            "direct"
        },
        bytes: data.len() as i64,
        format: out_ext.into(),
        cache,
    };
    let mut response = (headers, data).into_response();
    response.extensions_mut().insert(observation);
    if !thumbnail {
        if let Some(s) = share.filter(|s| !s.owner) {
            response
                .extensions_mut()
                .insert(crate::sharing::PendingCount {
                    id: s.id,
                    download: is_download,
                });
        }
    }
    Ok(response)
}
pub async fn thumbnail(
    State(app): State<App>,
    h: HeaderMap,
    Path(file): Path<String>,
    Query(mut t): Query<Transform>,
) -> Result<Response> {
    let id = file
        .rsplit_once('.')
        .map(|p| p.0)
        .ok_or_else(Error::missing)?;
    let im = authorize(&app, &h, id, t.share.as_deref(), t.album.as_deref()).await?;
    let im = crate::versions::resolve(&app, im, t.version).await?;
    let format = if im.frames > 1 { "gif" } else { "webp" };
    t = Transform {
        share: t.share,
        album: t.album,
        version: t.version,
        w: Some(600),
        format: Some(format.into()),
        ..Default::default()
    };
    deliver_inner(app, h, format!("{id}.{format}"), t, true).await
}
pub async fn public_info(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(t): Query<Transform>,
) -> Result<Json<Value>> {
    let im = authorize(&app, &h, &id, t.share.as_deref(), t.album.as_deref()).await?;
    let im = crate::versions::resolve(&app, im, t.version).await?;
    let share = if let Some(raw) = t.share.as_deref() {
        Some(crate::sharing::access(&app, &h, &im, raw).await?)
    } else {
        None
    };
    let mut info = json!({"id":im.id,"custom_slug":im.custom_slug,"title":im.title,"extension":im.extension,"width":im.width,"height":im.height,"size":im.size,"mime":im.mime,"allow_download":share.as_ref().is_none_or(|s|s.allow_original||s.owner),"allow_transform":share.as_ref().is_none_or(|s|s.allow_transform||s.owner)});
    if share.as_ref().is_some_and(|s| s.show_description) {
        info["description"] = json!(im.description);
    }
    if share.as_ref().is_some_and(|s| s.show_metadata) {
        info["metadata"] = im.metadata;
        info["original_filename"] = json!(im.original_filename);
        info["sha256"] = json!(im.sha256);
    }
    Ok(Json(info))
}

// Trash preview is a separate, owner-only API route; ordinary delivery remains revoked.
pub async fn owner_preview(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response> {
    let u = auth::user(&app, &h).await?;
    let im = own(&app, u.id, &id).await?;
    if im.moderation_blocked {
        return Err(Error::missing());
    }
    let data = app
        .store
        .get(&object_store::path::Path::from(im.storage_key))
        .await?
        .bytes()
        .await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        im.mime.parse().map_err(Error::internal)?,
    );
    headers.insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    let mut response = (headers, data).into_response();
    response
        .extensions_mut()
        .insert(crate::operations::Metered {
            owner: u.id,
            bytes: im.size,
            archive: false,
        });
    Ok(response)
}
