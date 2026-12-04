use crate::{
    auth,
    error::{Error, Result},
    media,
    processing::Transform,
    state::App,
};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    time::Duration,
};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub folder: Option<Uuid>,
    pub collection: Option<Uuid>,
    pub visibility: String,
    pub tags: Vec<String>,
    pub filename_pattern: String,
    pub format: String,
    pub quality: u8,
    pub expires_hours: Option<i32>,
    pub duplicates: String,
    pub relative_path: String,
    pub retain_metadata: bool,
    pub use_folder_defaults: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            folder: None,
            collection: None,
            visibility: "private".into(),
            tags: vec![],
            filename_pattern: "{name}".into(),
            format: "original".into(),
            quality: 90,
            expires_hours: None,
            duplicates: "keep".into(),
            relative_path: String::new(),
            retain_metadata: false,
            use_folder_defaults: true,
        }
    }
}
impl Options {
    pub async fn validate(&self, app: &App, owner: Uuid) -> Result<()> {
        media::visibility(&self.visibility)?;
        media::folder_owned(app, owner, self.folder).await?;
        media::collection_owned(app, owner, self.collection).await?;
        if self.tags.len() > 30
            || self
                .tags
                .iter()
                .any(|s| s.len() > 40 || s.chars().any(char::is_control))
            || self.quality == 0
            || self.quality > 100
            || !["original", "png", "jpg", "webp", "gif"].contains(&self.format.as_str())
            || !["keep", "skip", "reject"].contains(&self.duplicates.as_str())
            || self.expires_hours.is_some_and(|v| !(1..=8760).contains(&v))
        {
            return Err(Error::bad("Invalid upload defaults."));
        }
        let mut pattern = self.filename_pattern.clone();
        for placeholder in [
            "{name}", "{id}", "{date}", "{time}", "{year}", "{month}", "{day}",
        ] {
            pattern = pattern.replace(placeholder, "");
        }
        if self.filename_pattern.is_empty()
            || self.filename_pattern.len() > 120
            || pattern
                .chars()
                .any(|c| c.is_control() || "/\\{}".contains(c))
        {
            return Err(Error::bad("Filename patterns support {name}, {id}, {date}, {time}, {year}, {month} and {day}."));
        }
        path_parts(&self.relative_path)?;
        Ok(())
    }
    pub fn filename(&self, original: &str, id: &str, extension: &str) -> String {
        let original = filename(original);
        let stem = original.rsplit_once('.').map(|v| v.0).unwrap_or(&original);
        let now = chrono::Utc::now();
        let mut name = self
            .filename_pattern
            .replace("{name}", stem)
            .replace("{id}", id);
        for (p, f) in [
            ("{date}", "%Y-%m-%d"),
            ("{time}", "%H-%M-%S"),
            ("{year}", "%Y"),
            ("{month}", "%m"),
            ("{day}", "%d"),
        ] {
            name = name.replace(p, &now.format(f).to_string());
        }
        let name = name.trim().chars().take(140).collect::<String>();
        format!("{}.{}", if name.is_empty() { id } else { &name }, extension)
    }
    pub fn transform(&self) -> Transform {
        Transform {
            quality: Some(self.quality),
            format: if self.format == "original" {
                None
            } else {
                Some(self.format.clone())
            },
            ..Default::default()
        }
    }
}
pub fn filename(raw: &str) -> String {
    let name = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("image")
        .chars()
        .filter(|c| !c.is_control())
        .take(180)
        .collect::<String>();
    if name.trim().is_empty() {
        "image".into()
    } else {
        name
    }
}
pub fn path_parts(raw: &str) -> Result<Vec<String>> {
    if raw.is_empty() {
        return Ok(vec![]);
    }
    if raw.len() > 2048 || raw.starts_with('/') || raw.contains('\\') {
        return Err(Error::bad("Invalid relative folder path."));
    }
    let parts: Vec<String> = raw.split('/').map(str::to_owned).collect();
    if parts.len() > 32
        || parts.iter().any(|p| {
            p.is_empty()
                || p == "."
                || p == ".."
                || p.len() > 120
                || p.contains(':')
                || p.chars().any(char::is_control)
        })
    {
        return Err(Error::bad("Invalid relative folder path."));
    }
    Ok(parts)
}
pub async fn route_path(
    app: &App,
    owner: Uuid,
    base: Option<Uuid>,
    path: &str,
) -> Result<Option<Uuid>> {
    let parts = path_parts(path)?;
    if parts.is_empty() {
        return Ok(base);
    }
    let max = crate::identity::Policy::load(app).await?.max_folder_depth;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,17))")
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
    let depth:i64=sqlx::query_scalar("WITH RECURSIVE parents AS (SELECT id,parent_id FROM folders WHERE id=$1 AND owner_id=$2 UNION ALL SELECT f.id,f.parent_id FROM folders f JOIN parents p ON f.id=p.parent_id) SELECT count(*) FROM parents").bind(base).bind(owner).fetch_one(&mut *tx).await?;
    if depth + parts.len() as i64 > max as i64 {
        return Err(Error::bad("Folder nesting limit exceeded."));
    }
    let mut parent = base;
    for part in parts {
        sqlx::query("INSERT INTO folders(id,owner_id,parent_id,name) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING").bind(Uuid::new_v4()).bind(owner).bind(parent).bind(&part).execute(&mut *tx).await?;
        parent=Some(sqlx::query_scalar("SELECT id FROM folders WHERE owner_id=$1 AND parent_id IS NOT DISTINCT FROM $2 AND name=$3").bind(owner).bind(parent).bind(part).fetch_one(&mut *tx).await?);
    }
    tx.commit().await?;
    Ok(parent)
}
pub struct TempFile(pub PathBuf);
impl TempFile {
    pub fn new(app: &App) -> Self {
        Self(
            app.data
                .join("tmp")
                .join(format!("{}.upload", Uuid::new_v4())),
        )
    }
}
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
pub async fn defaults(app: &App, u: &auth::User) -> Result<Options> {
    let options = serde_json::from_value(match u.settings.get("uploads") {
        Some(v) => v.clone(),
        None => json!(crate::identity::Policy::load(app).await?.default_uploads),
    })
    .map_err(|_| Error::bad("Invalid saved upload defaults. Reset them in Upload settings."))?;
    // Deleted destinations revert to the root; never silently use a different owner's folder.
    let mut options: Options = options;
    if media::folder_owned(app, u.id, options.folder)
        .await
        .is_err()
    {
        options.folder = None;
    }
    if media::collection_owned(app, u.id, options.collection)
        .await
        .is_err()
    {
        options.collection = None;
    }
    Ok(options)
}
pub async fn get_defaults(State(app): State<App>, h: HeaderMap) -> Result<Json<Options>> {
    let u = auth::user(&app, &h).await?;
    Ok(Json(defaults(&app, &u).await?))
}
pub async fn save_defaults(
    State(app): State<App>,
    h: HeaderMap,
    Json(mut options): Json<Options>,
) -> Result<Json<Options>> {
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "upload").await?;
    options.relative_path.clear();
    options.validate(&app, u.id).await?;
    sqlx::query("UPDATE users SET settings=jsonb_set(settings,'{uploads}',$1,true) WHERE id=$2")
        .bind(json!(options))
        .bind(u.id)
        .execute(&app.db)
        .await?;
    Ok(Json(options))
}
#[derive(Deserialize)]
pub struct Start {
    pub filename: String,
    pub size: i64,
    pub options: Option<Options>,
    pub fingerprint: Option<String>,
}
#[derive(sqlx::FromRow)]
struct Session {
    id: Uuid,
    filename: String,
    size: i64,
    offset_bytes: i64,
    options: Value,
    result: Option<Value>,
    fingerprint: Option<String>,
}
fn session_path(app: &App, id: Uuid) -> PathBuf {
    app.data.join("uploads").join(id.to_string())
}
pub async fn start(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Start>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "upload").await?;
    let policy = crate::identity::Policy::load(&app).await?;
    auth::rate(
        &app,
        &format!("upload-start:{}", u.id),
        policy.uploads_per_minute,
        60,
    )
    .await?;
    let maximum = if policy.max_upload_bytes > 0 {
        policy
            .max_upload_bytes
            .min(app.config.uploads.max_file_bytes)
    } else {
        app.config.uploads.max_file_bytes
    };
    if p.size < 1 || p.size > maximum {
        return Err(Error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Image exceeds the upload limit.".into(),
        ));
    }
    if p.fingerprint.as_ref().is_some_and(|v| {
        v.len() != 64
            || !v
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }) {
        return Err(Error::bad(
            "Fingerprint must be a lowercase SHA-256 digest.",
        ));
    }
    let options = if let Some(o) = p.options {
        o
    } else {
        defaults(&app, &u).await?
    };
    options.validate(&app, u.id).await?;
    let mut tx = app.db.begin().await?;
    // Serialize global reservations, then the per-account quota with regular imports.
    sqlx::query("SELECT pg_advisory_xact_lock(17042030)")
        .execute(&mut *tx)
        .await?;
    let quota: i64 = sqlx::query_scalar("SELECT quota FROM users WHERE id=$1 FOR UPDATE")
        .bind(u.id)
        .fetch_one(&mut *tx)
        .await?;
    let (count,reserved):(i64,i64)=sqlx::query_as("SELECT count(*),COALESCE(sum(size),0)::bigint FROM upload_sessions WHERE owner_id=$1 AND result IS NULL AND expires_at>now()").bind(u.id).fetch_one(&mut *tx).await?;
    let global:i64=sqlx::query_scalar("SELECT COALESCE(sum(size),0)::bigint FROM upload_sessions WHERE result IS NULL AND expires_at>now()").fetch_one(&mut *tx).await?;
    let used: i64 =
        sqlx::query_scalar("SELECT ((SELECT COALESCE(sum(size),0) FROM images WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM image_versions WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM files WHERE owner_id=$1))::bigint")
            .bind(u.id)
            .fetch_one(&mut *tx)
            .await?;
    if count >= 10 || global + p.size > 1024 * 1024 * 1024 || used + reserved + p.size > quota {
        return Err(Error(StatusCode::TOO_MANY_REQUESTS,"Upload reservations are full. Finish or cancel pending uploads, or increase your storage quota.".into()));
    }
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO upload_sessions(id,owner_id,filename,size,options,fingerprint) VALUES($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(u.id)
    .bind(filename(&p.filename))
    .bind(p.size)
    .bind(json!(options))
    .bind(p.fingerprint)
    .execute(&mut *tx)
    .await?;
    tokio::fs::create_dir_all(app.data.join("uploads")).await?;
    tokio::fs::File::create(session_path(&app, id)).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"id":id,"offset":0,"chunk_size":1024*1024,"expires_in":86400}),
    ))
}
pub async fn sessions(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'filename',filename,'size',size,'offset',offset_bytes,'fingerprint',fingerprint,'expires_at',expires_at) FROM upload_sessions WHERE owner_id=$1 AND result IS NULL AND expires_at>now() ORDER BY created_at").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn status(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let value:Option<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'filename',filename,'size',size,'offset',offset_bytes,'result',result,'fingerprint',fingerprint,'options',options,'expires_at',expires_at) FROM upload_sessions WHERE id=$1 AND owner_id=$2 AND expires_at>now()").bind(id).bind(u.id).fetch_optional(&app.db).await?;
    Ok(Json(value.ok_or_else(Error::missing)?))
}
pub async fn chunk(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    data: Bytes,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "upload").await?;
    if data.is_empty() || data.len() > 1024 * 1024 {
        return Err(Error::bad("Send a chunk of 1–1048576 bytes."));
    }
    let offset: i64 = h
        .get("upload-offset")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| Error::bad("Upload-Offset header is required."))?;
    let mut tx = app.db.begin().await?;
    let s=sqlx::query_as::<_,Session>("SELECT id,filename,size,offset_bytes,options,result,fingerprint FROM upload_sessions WHERE id=$1 AND owner_id=$2 AND expires_at>now() FOR UPDATE").bind(id).bind(u.id).fetch_optional(&mut *tx).await?.ok_or_else(Error::missing)?;
    if s.result.is_some() || offset != s.offset_bytes || offset + data.len() as i64 > s.size {
        return Err(Error(StatusCode::CONFLICT,"Upload offset does not match. Read the upload status and resume from its confirmed offset.".into()));
    }
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .open(session_path(&app, id))
        .await?;
    // Discard bytes from an interrupted transaction before appending a retry.
    file.set_len(offset as u64).await?;
    file.seek(std::io::SeekFrom::Start(offset as u64)).await?;
    file.write_all(&data).await?;
    file.sync_data().await?;
    let next = offset + data.len() as i64;
    sqlx::query("UPDATE upload_sessions SET offset_bytes=$1 WHERE id=$2")
        .bind(next)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"offset":next})))
}
pub async fn finish(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "upload").await?;
    let _permit = app.upload.acquire().await.map_err(Error::internal)?;
    let s=sqlx::query_as::<_,Session>("SELECT id,filename,size,offset_bytes,options,result,fingerprint FROM upload_sessions WHERE id=$1 AND owner_id=$2 AND expires_at>now()").bind(id).bind(u.id).fetch_optional(&app.db).await?.ok_or_else(Error::missing)?;
    if let Some(value) = s.result {
        return Ok(Json(value));
    }
    if s.size != s.offset_bytes {
        return Err(Error::bad("Upload is incomplete."));
    }
    if let Some(expected) = &s.fingerprint {
        use sha2::{Digest, Sha256};
        use tokio::io::AsyncReadExt;
        let mut file = tokio::fs::File::open(session_path(&app, id)).await?;
        let mut digest = Sha256::new();
        let mut buffer = [0u8; 65536];
        loop {
            let count = file.read(&mut buffer).await?;
            if count == 0 {
                break;
            }
            digest.update(&buffer[..count]);
        }
        if hex::encode(digest.finalize()) != *expected {
            return Err(Error(
                StatusCode::CONFLICT,
                "Uploaded bytes do not match this file. Cancel and start a fresh upload.".into(),
            ));
        }
    }
    let options: Options = serde_json::from_value(s.options).map_err(Error::internal)?;
    let result = media::ingest(
        &app,
        u.id,
        &s.filename,
        &session_path(&app, s.id),
        options,
        if crate::identity::bearer(&h).is_some() {
            "API"
        } else {
            "Web"
        },
        None,
        Some(id),
    )
    .await?;
    let _ = tokio::fs::remove_file(session_path(&app, id)).await;
    Ok(Json(result))
}
pub async fn cancel(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let r = sqlx::query("DELETE FROM upload_sessions WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::missing());
    }
    let _ = tokio::fs::remove_file(session_path(&app, id)).await;
    Ok(Json(json!({"success":true})))
}
pub async fn cleanup(app: &App) -> Result<()> {
    let ids: Vec<Uuid> =
        sqlx::query_scalar("DELETE FROM upload_sessions WHERE expires_at<now() RETURNING id")
            .fetch_all(&app.db)
            .await?;
    for id in ids {
        let _ = tokio::fs::remove_file(session_path(app, id)).await;
    }
    // Also reclaim files left by account deletion or a rolled-back reservation.
    if let Ok(mut files) = tokio::fs::read_dir(app.data.join("uploads")).await {
        while let Some(entry) = files.next_entry().await? {
            if let Ok(id) = Uuid::parse_str(&entry.file_name().to_string_lossy()) {
                let exists: bool =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM upload_sessions WHERE id=$1)")
                        .bind(id)
                        .fetch_one(&app.db)
                        .await?;
                if !exists
                    && entry.metadata().await?.modified().ok().is_some_and(|v| {
                        v.elapsed().unwrap_or_default() > Duration::from_secs(3600)
                    })
                {
                    let _ = tokio::fs::remove_file(entry.path()).await;
                }
            }
        }
    }
    Ok(())
}
// Accept only globally routable destinations. Pin every DNS result to the connection and revalidate redirects.
pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(o[0] == 0
                || o[0] == 10
                || o[0] == 127
                || o[0] >= 224
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 169 && o[1] == 254)
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && (o[1] == 168 || o[1] == 0 || (o[1] == 88 && o[2] == 99)))
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19 || (o[1] == 51 && o[2] == 100)))
                || (o[0] == 203 && o[1] == 0 && o[2] == 113))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            s[0] >= 0x2000
                && s[0] <= 0x3fff
                && !(s[0] == 0x2001 && (s[1] < 0x200 || s[1] == 0xdb8))
                && s[0] != 0x2002
                && !(s[0] == 0x3fff && s[1] <= 0x0fff)
        }
    }
}
pub async fn safe_response(raw: &str) -> Result<reqwest::Response> {
    if raw.len() > 2048 {
        return Err(Error::bad("URL is too long."));
    }
    let mut url =
        url::Url::parse(raw).map_err(|_| Error::bad("Enter a valid public image URL."))?;
    for _ in 0..5 {
        if !["https", "http"].contains(&url.scheme())
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || ![Some(80), Some(443)].contains(&url.port_or_known_default())
        {
            return Err(Error::bad("Use an HTTP or HTTPS image URL on port 80 or 443 without credentials or fragments."));
        }
        let host = url
            .host_str()
            .ok_or_else(|| Error::bad("URL has no host."))?
            .trim_matches(['[', ']'])
            .to_owned();
        let port = url.port_or_known_default().unwrap();
        let addrs: Vec<SocketAddr> = tokio::time::timeout(
            Duration::from_secs(5),
            tokio::net::lookup_host((host.as_str(), port)),
        )
        .await
        .map_err(|_| Error::bad("DNS lookup timed out."))?
        .map_err(|_| Error::bad("Image host could not be resolved."))?
        .collect();
        if addrs.is_empty() || addrs.iter().any(|v| !public_ip(v.ip())) {
            return Err(Error::bad(
                "Remote imports require a public internet address.",
            ));
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .resolve_to_addrs(&host, &addrs)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(Error::internal)?;
        let response = client
            .get(url.clone())
            .header("User-Agent", "Luma image importer")
            .send()
            .await
            .map_err(|_| Error::bad("Could not fetch the remote image."))?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Error::bad("Remote server returned an invalid redirect."))?;
            url = url
                .join(location)
                .map_err(|_| Error::bad("Remote server returned an invalid redirect."))?;
            continue;
        }
        if !response.status().is_success() {
            return Err(Error::bad("Remote server did not return an image."));
        }
        return Ok(response);
    }
    Err(Error::bad("Remote image has too many redirects."))
}
#[derive(Deserialize)]
pub struct Remote {
    pub url: String,
    pub options: Option<Options>,
}
pub async fn remote(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Remote>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "upload").await?;
    auth::rate(&app, &format!("remote:{}", u.id), 10, 60).await?;
    let _permit = app.upload.acquire().await.map_err(Error::internal)?;
    let options = if let Some(o) = p.options {
        o
    } else {
        defaults(&app, &u).await?
    };
    options.validate(&app, u.id).await?;
    let mut response = safe_response(&p.url).await?;
    if response
        .content_length()
        .is_some_and(|n| n > app.config.uploads.max_file_bytes as u64)
    {
        return Err(Error::bad("Remote image exceeds the upload limit."));
    }
    let name = response
        .url()
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or("remote-image")
        .to_owned();
    let input = TempFile::new(&app);
    let mut file = tokio::fs::File::create(&input.0).await?;
    let mut count = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| Error::bad("Remote download was interrupted."))?
    {
        count += chunk.len();
        if count > app.config.uploads.max_file_bytes as usize {
            return Err(Error::bad("Remote image exceeds the upload limit."));
        }
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);
    Ok(Json(
        media::ingest(&app, u.id, &name, &input.0, options, "URL", None, None).await?,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_internal_addresses() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "172.16.1.2",
            "192.168.1.1",
            "100.100.100.200",
            "198.18.1.1",
            "::1",
            "::ffff:127.0.0.1",
            "fc00::1",
            "2002:7f00:1::",
            "2001:db8::1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()), "{ip}");
        }
        assert!(public_ip("1.1.1.1".parse().unwrap()));
        assert!(public_ip("2606:4700::1111".parse().unwrap()));
    }
    #[test]
    fn bounded_folder_paths() {
        for path in ["../secret", "/root", "a//b", "a\\b", "a/./b", "C:/x"] {
            assert!(path_parts(path).is_err());
        }
        assert!(path_parts("Screenshots/2026").is_ok_and(|parts| parts.len() == 2));
    }
}

struct Extracted {
    directory: PathBuf,
    files: Vec<(String, PathBuf)>,
}
impl Drop for Extracted {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}
fn extract_archive(
    input: &std::path::Path,
    directory: PathBuf,
    max_file: u64,
) -> Result<Extracted> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::fs::File::open(input)?)
        .map_err(|_| Error::bad("Invalid or unsupported ZIP archive."))?;
    if archive.len() > 300 {
        return Err(Error::bad(
            "ZIP archives are limited to 300 entries and 100 images.",
        ));
    }
    let mut total = 0u64;
    let mut count = 0;
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|_| Error::bad("Encrypted or invalid ZIP entries are not supported."))?;
        let name = file
            .name()
            .map_err(|_| Error::bad("ZIP entry has an invalid filename."))?;
        let raw = name.trim_end_matches('/');
        path_parts(raw)?;
        if file.enclosed_name().is_none()
            || file.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000)
        {
            return Err(Error::bad(
                "ZIP paths must stay inside their folder and cannot contain symbolic links.",
            ));
        }
        if file.is_dir() {
            continue;
        }
        let ext = raw.rsplit('.').next().unwrap_or("").to_lowercase();
        if ![
            "png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "ico",
        ]
        .contains(&ext.as_str())
        {
            return Err(Error::bad(
                "ZIP archives may contain only supported image files and directories.",
            ));
        }
        count += 1;
        total = total.saturating_add(file.size());
        if count > 100
            || file.size() > max_file
            || total > 200 * 1024 * 1024
            || file.size() > file.compressed_size().max(1).saturating_mul(200)
        {
            return Err(Error::bad(
                "ZIP extraction exceeds the 100-image, 200 MB or 200:1 compression limit.",
            ));
        }
    }
    if count == 0 {
        return Err(Error::bad("The ZIP archive contains no images."));
    }
    std::fs::create_dir(&directory)?;
    let mut extracted = Extracted {
        directory,
        files: vec![],
    };
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|_| Error::bad("Invalid ZIP entry."))?;
        if file.is_dir() {
            continue;
        }
        let name = file
            .name()
            .map_err(|_| Error::bad("ZIP entry has an invalid filename."))?
            .into_owned();
        let expected = file.size();
        let path = extracted.directory.join(index.to_string());
        let mut out = std::fs::File::create(&path)?;
        let count = std::io::copy(&mut file.take(expected + 1), &mut out)
            .map_err(|_| Error::bad("ZIP entry is corrupt."))?;
        if count != expected {
            return Err(Error::bad("ZIP entry has an invalid size."));
        }
        extracted.files.push((name, path));
    }
    Ok(extracted)
}
pub async fn archive(
    State(app): State<App>,
    h: HeaderMap,
    mut multipart: axum::extract::Multipart,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "upload").await?;
    auth::rate(&app, &format!("archive:{}", u.id), 3, 300).await?;
    let _permit = app.upload.acquire().await.map_err(Error::internal)?;
    let mut options = defaults(&app, &u).await?;
    let input = TempFile::new(&app);
    let mut received = false;
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| Error::bad("Invalid multipart archive."))?
    {
        if field.name() == Some("options") {
            let mut data = Vec::new();
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|_| Error::bad("Invalid archive options."))?
            {
                if data.len() + chunk.len() > 8192 {
                    return Err(Error::bad("Archive options are too large."));
                }
                data.extend_from_slice(&chunk);
            }
            options = serde_json::from_slice(&data)
                .map_err(|_| Error::bad("Invalid archive options."))?;
            continue;
        }
        if field.name() != Some("file") {
            continue;
        }
        if received {
            return Err(Error::bad("Send one ZIP archive per request."));
        }
        received = true;
        let mut file = tokio::fs::File::create(&input.0).await?;
        let mut size = 0;
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| Error::bad("Archive upload was interrupted."))?
        {
            size += chunk.len();
            if size > app.config.uploads.max_file_bytes as usize {
                return Err(Error::bad("ZIP archive exceeds the upload limit."));
            }
            file.write_all(&chunk).await?;
        }
        file.flush().await?;
    }
    if !received {
        return Err(Error::bad("Use the multipart field named file."));
    }
    options.validate(&app, u.id).await?;
    let input_path = input.0.clone();
    let directory = app
        .data
        .join("tmp")
        .join(format!("archive-{}", Uuid::new_v4()));
    let max = app.config.uploads.max_file_bytes as u64;
    let extracted =
        tokio::task::spawn_blocking(move || extract_archive(&input_path, directory, max))
            .await
            .map_err(Error::internal)??;
    let mut results = vec![];
    for (name, path) in &extracted.files {
        let mut per_file = options.clone();
        if let Some((parent, _)) = name.rsplit_once('/') {
            per_file.relative_path = if per_file.relative_path.is_empty() {
                parent.into()
            } else {
                format!("{}/{parent}", per_file.relative_path)
            };
        }
        match media::ingest(&app, u.id, name, path, per_file, "ZIP", None, None).await {
            Ok(result) => results.push(json!({"filename":name,"success":true,"image":result})),
            Err(error) => results.push(json!({"filename":name,"success":false,"error":error.1})),
        }
    }
    Ok(Json(json!({"results":results})))
}
