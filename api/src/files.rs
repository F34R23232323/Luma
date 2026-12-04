use crate::{
    auth,
    error::{Error, Result},
    identity,
    state::{hash, token, App},
    uploads::TempFile,
};
use axum::{
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use object_store::ObjectStoreExt;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

const MAX: usize = 20 * 1024 * 1024;
const CODE_MAX: usize = 256 * 1024;
#[derive(sqlx::FromRow)]
struct File {
    id: Uuid,
    owner_id: Uuid,
    filename: String,
    mime: String,
    kind: String,
    size: i64,
    storage_key: String,
    share_hash: Option<String>,
    share_expires_at: Option<chrono::DateTime<chrono::Utc>>,
    created_at: chrono::DateTime<chrono::Utc>,
}
impl File {
    fn public(&self) -> Value {
        json!({"id":self.id,"filename":self.filename,"mime":self.mime,"kind":self.kind,"size":self.size,"created_at":self.created_at,"shared":self.share_hash.is_some() && self.share_expires_at.is_some_and(|v|v>chrono::Utc::now()),"share_expires_at":self.share_expires_at})
    }
}
fn classify(name: &str, b: &[u8]) -> Result<(&'static str, &'static str)> {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if ["svg", "svgz", "avif", "heic", "heif"].contains(&ext.as_str()) {
        return Err(Error::bad("SVG, AVIF and HEIC/HEIF are not supported."));
    }
    let result = match ext.as_str() {
        "pdf" if b.starts_with(b"%PDF-") => Some(("document", "application/pdf")),
        "zip" if b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06") => {
            Some(("archive", "application/zip"))
        }
        "mp4" | "m4v" if b.get(4..8) == Some(b"ftyp") => Some(("video", "video/mp4")),
        "m4a" if b.get(4..8) == Some(b"ftyp") => Some(("audio", "audio/mp4")),
        "webm" if b.starts_with(b"\x1a\x45\xdf\xa3") => Some(("video", "video/webm")),
        "mp3" if b.starts_with(b"ID3") || (b.len() > 1 && b[0] == 0xff && b[1] & 0xe0 == 0xe0) => {
            Some(("audio", "audio/mpeg"))
        }
        "wav" if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WAVE") => {
            Some(("audio", "audio/wav"))
        }
        "ogg" | "opus" if b.starts_with(b"OggS") => Some(("audio", "audio/ogg")),
        "flac" if b.starts_with(b"fLaC") => Some(("audio", "audio/flac")),
        _ => None,
    };
    if let Some(result) = result {
        return Ok(result);
    }
    if [
        "pdf", "zip", "mp4", "m4v", "m4a", "webm", "mp3", "wav", "ogg", "opus", "flac",
    ]
    .contains(&ext.as_str())
    {
        return Err(Error::bad(
            "The file signature does not match its extension.",
        ));
    }
    if b.len() <= CODE_MAX
        && std::str::from_utf8(b).is_ok_and(|s| {
            !s.chars()
                .any(|c| c.is_control() && !['\n', '\r', '\t'].contains(&c))
        })
    {
        return Ok(("code", "text/plain; charset=utf-8"));
    }
    Err(Error::bad("Use UTF-8 text/code up to 256 KiB, PDF, ZIP, MP4, WebM, MP3, M4A, WAV, Ogg, Opus or FLAC. Upload images in the image library."))
}
#[derive(Deserialize, Default)]
pub struct List {
    pub page: Option<i64>,
    pub q: Option<String>,
}
pub async fn list(
    State(app): State<App>,
    h: HeaderMap,
    Query(q): Query<List>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "library").await?;
    let search = q.q.unwrap_or_default();
    if search.len() > 200 {
        return Err(Error::bad("Search is too long."));
    }
    let rows:Vec<File>=sqlx::query_as("SELECT * FROM files WHERE owner_id=$1 AND filename ILIKE '%'||$2||'%' ORDER BY created_at DESC,id LIMIT 51 OFFSET $3").bind(u.id).bind(search).bind(q.page.unwrap_or(0).clamp(0,10000)*50).fetch_all(&app.db).await?;
    Ok(Json(
        json!({"files":rows.iter().take(50).map(File::public).collect::<Vec<_>>(),"more":rows.len()>50}),
    ))
}
pub async fn upload(
    State(app): State<App>,
    h: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "upload").await?;
    let _permit = app.upload.clone().try_acquire_owned().map_err(|_| {
        Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Uploads are busy. Try again shortly.".into(),
        )
    })?;
    let temp = TempFile::new(&app);
    let mut filename = None;
    let mut size = 0usize;
    let maximum = MAX.min(app.config.uploads.max_file_bytes as usize);
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| Error::bad("Invalid multipart body."))?
    {
        if field.name() != Some("file") || filename.is_some() {
            return Err(Error::bad("Send exactly one multipart file field."));
        }
        let name = field.file_name().unwrap_or("paste.txt").to_owned();
        if name.is_empty()
            || name.len() > 180
            || name
                .chars()
                .any(|c| c.is_control() || ['/', '\\', '"'].contains(&c))
        {
            return Err(Error::bad(
                "Use a filename of 1–180 bytes without paths or control characters.",
            ));
        }
        let mut output = tokio::fs::File::create(&temp.0).await?;
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| Error::bad("Upload interrupted."))?
        {
            size += chunk.len();
            if size > maximum {
                return Err(Error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "File exceeds the configured upload limit (maximum 20 MiB).".into(),
                ));
            }
            output.write_all(&chunk).await?;
        }
        output.flush().await?;
        filename = Some(name);
    }
    let filename = filename.ok_or_else(|| Error::bad("Choose a file."))?;
    if size == 0 {
        return Err(Error::bad("Empty files cannot be saved."));
    }
    let policy = crate::operations::upload_check(&app, u.id, &temp.0).await?;
    let bytes = tokio::fs::read(&temp.0).await?;
    let (kind, mime) = classify(&filename, &bytes)?;
    let sha = hash(&bytes);
    let key = crate::storage::key(&app, u.id, &sha, "bin");
    let id = Uuid::new_v4();
    let mut tx = app.db.begin().await?;
    let quota:i64=sqlx::query_scalar("SELECT quota FROM users WHERE id=$1 AND NOT disabled AND approved AND email_verified AND EXISTS(SELECT 1 FROM roles WHERE name=users.role AND ('*'=ANY(permissions) OR 'upload'=ANY(permissions))) FOR UPDATE").bind(u.id).fetch_optional(&mut *tx).await?.ok_or_else(Error::missing)?;
    let used:i64=sqlx::query_scalar("SELECT ((SELECT COALESCE(sum(size),0) FROM images WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM image_versions WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM files WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM upload_sessions WHERE owner_id=$1 AND result IS NULL AND expires_at>now()))::bigint").bind(u.id).fetch_one(&mut *tx).await?;
    if used.saturating_add(size as i64) > quota {
        return Err(Error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Your storage quota has been reached.".into(),
        ));
    }
    crate::operations::count_upload(&mut tx, u.id, &policy).await?;
    app.store
        .put(&object_store::path::Path::from(key.clone()), bytes.into())
        .await?;
    sqlx::query("INSERT INTO files(id,owner_id,filename,mime,kind,size,storage_key,sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8)").bind(id).bind(u.id).bind(filename).bind(mime).bind(kind).bind(size as i64).bind(key).bind(sha).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO events(owner_id,kind,detail,bytes) VALUES($1,'upload','Saved a file or code paste',$2)").bind(u.id).bind(size as i64).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({"id":id})))
}
#[derive(Deserialize, Default)]
pub struct Access {
    pub token: Option<String>,
    pub download: Option<bool>,
}
async fn authorize(app: &App, h: &HeaderMap, id: Uuid, q: &Access) -> Result<File> {
    let f:File=sqlx::query_as("SELECT f.* FROM files f JOIN users u ON u.id=f.owner_id WHERE f.id=$1 AND NOT u.disabled AND u.approved AND u.email_verified").bind(id).fetch_optional(&app.db).await?.ok_or_else(Error::missing)?;
    if let Ok(u) = auth::user(app, h).await {
        if u.id == f.owner_id {
            identity::permission(app, &u, "library").await?;
            return Ok(f);
        }
    }
    if q.token
        .as_ref()
        .is_some_and(|t| t.len() == 64 && f.share_hash.as_ref() == Some(&hash(t)))
        && f.share_expires_at.is_some_and(|v| v > chrono::Utc::now())
    {
        return Ok(f);
    }
    Err(Error::missing())
}
pub async fn get(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(q): Query<Access>,
) -> Result<Json<Value>> {
    Ok(Json(authorize(&app, &h, id, &q).await?.public()))
}
pub async fn content(
    State(app): State<App>,
    method: axum::http::Method,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(q): Query<Access>,
) -> Result<Response> {
    let f = authorize(&app, &h, id, &q).await?;
    let range = h
        .get(header::RANGE)
        .map(|value| {
            value
                .to_str()
                .ok()
                .and_then(|value| byte_range(value, f.size as u64))
                .ok_or_else(|| {
                    Error(
                        StatusCode::RANGE_NOT_SATISFIABLE,
                        "Use one valid byte range.".into(),
                    )
                })
        })
        .transpose()?;
    let length = range.as_ref().map_or(f.size, |r| (r.end - r.start) as i64);
    let object = app
        .store
        .get_opts(
            &object_store::path::Path::from(f.storage_key),
            object_store::GetOptions {
                range: range.clone().map(object_store::GetRange::Bounded),
                head: method == axum::http::Method::HEAD,
                ..Default::default()
            },
        )
        .await?;
    if object.meta.size != f.size as u64 {
        return Err(Error::bad("Stored file size mismatch."));
    }
    if method != axum::http::Method::HEAD {
        crate::operations::bandwidth(&app, f.owner_id, length).await?;
    }
    // Documents and archives are always downloads. Text never becomes executable HTML.
    let inline =
        !q.download.unwrap_or(false) && ["code", "audio", "video"].contains(&f.kind.as_str());
    let mut response = if method == axum::http::Method::HEAD {
        Body::empty().into_response()
    } else {
        Body::from_stream(object.into_stream()).into_response()
    };
    if range.is_some() {
        *response.status_mut() = StatusCode::PARTIAL_CONTENT;
    }
    let headers = response.headers_mut();
    headers.insert(header::ACCEPT_RANGES, "bytes".parse().unwrap());
    if let Some(r) = range {
        headers.insert(
            header::CONTENT_RANGE,
            format!("bytes {}-{}/{}", r.start, r.end - 1, f.size)
                .parse()
                .map_err(Error::internal)?,
        );
    }
    headers.insert(
        header::CONTENT_TYPE,
        f.mime.parse().map_err(Error::internal)?,
    );
    headers.insert(
        header::CONTENT_LENGTH,
        length.to_string().parse().map_err(Error::internal)?,
    );
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    headers.insert(
        "content-security-policy",
        "default-src 'none'; sandbox".parse().unwrap(),
    );
    let safe: String = f
        .filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || ['.', '-', '_'].contains(&c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded: String = url::form_urlencoded::byte_serialize(f.filename.as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    headers.insert(
        header::CONTENT_DISPOSITION,
        format!(
            "{}; filename=\"{}\"; filename*=UTF-8''{}",
            if inline { "inline" } else { "attachment" },
            safe,
            encoded
        )
        .parse()
        .map_err(Error::internal)?,
    );
    Ok(response)
}
fn byte_range(value: &str, size: u64) -> Option<std::ops::Range<u64>> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if start.is_empty() {
        let suffix: u64 = end.parse().ok()?;
        return (suffix > 0 && size > 0).then_some(size.saturating_sub(suffix)..size);
    }
    let start: u64 = start.parse().ok()?;
    let end = if end.is_empty() {
        size
    } else {
        end.parse::<u64>().ok()?.saturating_add(1).min(size)
    };
    (start < end && start < size).then_some(start..end)
}
#[derive(Deserialize)]
pub struct Share {
    pub days: i32,
}
pub async fn share(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<Share>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "share").await?;
    if !(1..=365).contains(&p.days) {
        return Err(Error::bad("Choose 1–365 days."));
    }
    let raw = token();
    let changed=sqlx::query("UPDATE files SET share_hash=$1,share_expires_at=now()+$2*interval '1 day' WHERE id=$3 AND owner_id=$4").bind(hash(&raw)).bind(p.days).bind(id).bind(u.id).execute(&app.db).await?;
    if changed.rows_affected() == 0 {
        return Err(Error::missing());
    }
    app.event(
        u.id,
        None,
        "share",
        "Created or rotated a file share link",
        0,
    )
    .await;
    Ok(Json(
        json!({"url":format!("{}/file/{}#{}",app.public_url,id,raw)}),
    ))
}
pub async fn revoke(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "share").await?;
    let changed = sqlx::query(
        "UPDATE files SET share_hash=NULL,share_expires_at=NULL WHERE id=$1 AND owner_id=$2",
    )
    .bind(id)
    .bind(u.id)
    .execute(&app.db)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::missing());
    }
    app.event(u.id, None, "share", "Revoked a file share link", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
pub async fn remove(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "library").await?;
    let changed = sqlx::query("DELETE FROM files WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    if changed.rows_affected() == 0 {
        return Err(Error::missing());
    }
    app.event(u.id, None, "delete", "Deleted a file or code paste", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_and_signatures() {
        assert_eq!(byte_range("bytes=2-5", 10), Some(2..6));
        assert_eq!(byte_range("bytes=-3", 10), Some(7..10));
        assert_eq!(byte_range("bytes=4-", 10), Some(4..10));
        assert!(byte_range("bytes=10-", 10).is_none());
        assert!(byte_range("bytes=0-1,3-4", 10).is_none());
        assert_eq!(
            classify("clip.mp4", b"\0\0\0\x18ftypmp42").ok().unwrap(),
            ("video", "video/mp4")
        );
        assert!(classify("clip.mp4", b"not video").is_err());
        assert!(classify("drawing.svg", b"<svg/>").is_err());
        assert_eq!(
            classify("example.unknown", b"hello <script>alert(1)</script>")
                .ok()
                .unwrap()
                .0,
            "code"
        );
        assert!(classify("binary.exe", b"MZ\0\x01").is_err());
        assert!(classify("large.txt", &vec![b'a'; CODE_MAX + 1]).is_err());
        assert!(classify("invalid.txt", b"\xff").is_err());
    }
}
