use crate::{
    auth,
    config::Branding,
    error::{Error, Result},
    identity,
    processing::{self, Transform},
    state::{hash, App},
    uploads::TempFile,
};
use axum::{
    extract::{Multipart, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;
pub const THEMES: &[&str] = &[
    "midnight",
    "amoled",
    "arctic",
    "obsidian",
    "aurora",
    "purple-glass",
    "ocean",
    "light",
    "system",
];
pub fn color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
fn link(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    url::Url::parse(value).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
            && value.len() <= 2048
    })
}
pub fn validate(brand: &Branding) -> Result<()> {
    if brand.name.trim().is_empty()
        || brand.name.len() > 40
        || !color(&brand.accent)
        || brand.background.as_deref().is_some_and(|v| !color(v))
        || brand.description.len() > 500
        || brand.login_heading.len() > 160
        || brand.login_subtitle.len() > 500
        || brand.footer.len() > 500
        || !THEMES.contains(&brand.default_theme.as_str())
        || ![&brand.support_url, &brand.terms_url, &brand.privacy_url]
            .iter()
            .all(|v| link(v))
        || brand.social_links.len() > 8
        || brand.social_links.iter().any(|v| {
            v.label.trim().is_empty() || v.label.len() > 40 || v.url.is_empty() || !link(&v.url)
        })
    {
        return Err(Error::bad(
            "Use valid branding text, hex colours, a supported theme and HTTPS links.",
        ));
    }
    Ok(())
}
fn file_owned() -> bool {
    std::env::var("BRANDING_SOURCE").as_deref() == Ok("file")
}
pub async fn effective(app: &App) -> Result<Branding> {
    let mut brand = app.config.branding.clone();
    if !file_owned() {
        let stored: Option<Value> =
            sqlx::query_scalar("SELECT value FROM brand_settings WHERE id=true")
                .fetch_optional(&app.db)
                .await?;
        if let Some(value) = stored {
            brand = serde_json::from_value(value)?;
        }
    }
    if let Ok(name) = std::env::var("APP_NAME") {
        brand.name = name;
    }
    if let Ok(accent) = std::env::var("ACCENT_COLOR") {
        brand.accent = accent;
    }
    Ok(brand)
}
pub async fn public(State(app): State<App>) -> Result<Json<Value>> {
    Ok(Json(serde_json::to_value(effective(&app).await?)?))
}
pub async fn get(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let user = auth::user(&app, &h).await?;
    identity::permission(&app, &user, "admin:settings").await?;
    let locked: Vec<_> = [("name", "APP_NAME"), ("accent", "ACCENT_COLOR")]
        .iter()
        .filter_map(|(field, key)| std::env::var(key).ok().map(|_| *field))
        .collect();
    Ok(Json(
        json!({"branding":effective(&app).await?,"source":if file_owned(){"file"}else{"database"},"locked_fields":locked,"restart_required":false}),
    ))
}
async fn validate_assets(app: &App, brand: &Branding) -> Result<()> {
    for (id, kind) in [
        (brand.logo, "logo"),
        (brand.favicon, "favicon"),
        (brand.font, "font"),
    ] {
        if let Some(id) = id {
            let valid: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM brand_assets WHERE id=$1 AND kind=$2)",
            )
            .bind(id)
            .bind(kind)
            .fetch_one(&app.db)
            .await?;
            if !valid {
                return Err(Error::bad(
                    "Choose an existing branding asset of the correct type.",
                ));
            }
        }
    }
    Ok(())
}
pub async fn save(
    State(app): State<App>,
    h: HeaderMap,
    Json(brand): Json<Branding>,
) -> Result<Json<Value>> {
    let user = auth::write_user(&app, &h).await?;
    identity::permission(&app, &user, "admin:settings").await?;
    if file_owned() {
        return Err(Error::bad(
            "Branding is owned by the operator's configuration files.",
        ));
    }
    validate(&brand)?;
    for (value, key) in [(&brand.name, "APP_NAME"), (&brand.accent, "ACCENT_COLOR")] {
        if std::env::var(key).is_ok_and(|locked| locked != *value) {
            return Err(Error::bad("An environment variable owns this field. Change it in the deployment configuration."));
        }
    }
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(1280658753,2)")
        .execute(&mut *tx)
        .await?;
    validate_assets(&app, &brand).await?;
    sqlx::query("INSERT INTO brand_settings(id,value) VALUES(true,$1) ON CONFLICT(id) DO UPDATE SET value=excluded.value,updated_at=now()").bind(serde_json::to_value(&brand)?).execute(&mut *tx).await?;
    crate::operations::audit(&mut tx, user.id, None, "Updated application branding").await?;
    tx.commit().await?;
    Ok(Json(serde_json::to_value(brand)?))
}
pub async fn reset(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let user = auth::write_user(&app, &h).await?;
    identity::permission(&app, &user, "admin:settings").await?;
    if file_owned() {
        return Err(Error::bad("Branding is owned by configuration files."));
    }
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(1280658753,2)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM brand_settings")
        .execute(&mut *tx)
        .await?;
    crate::operations::audit(
        &mut tx,
        user.id,
        None,
        "Reset branding to deployment defaults",
    )
    .await?;
    tx.commit().await?;
    public(State(app)).await
}
pub async fn assets(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let user = auth::user(&app, &h).await?;
    identity::permission(&app, &user, "admin:settings").await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'kind',kind,'mime',mime,'size',octet_length(bytes),'created_at',created_at) FROM brand_assets ORDER BY created_at DESC").fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn upload(
    State(app): State<App>,
    h: HeaderMap,
    Path(kind): Path<String>,
    mut form: Multipart,
) -> Result<Json<Value>> {
    use tokio::io::AsyncWriteExt;
    let user = auth::write_user(&app, &h).await?;
    identity::permission(&app, &user, "admin:settings").await?;
    if !["logo", "favicon", "font"].contains(&kind.as_str()) {
        return Err(Error::bad("Choose logo, favicon or font."));
    }
    auth::rate(&app, &format!("brand-assets:{}", user.id), 20, 3600).await?;
    let _permit = app.upload.acquire().await.map_err(Error::internal)?;
    let input = TempFile::new(&app);
    let mut bytes = Vec::new();
    let mut found = false;
    while let Some(mut field) = form
        .next_field()
        .await
        .map_err(|_| Error::bad("Invalid branding upload."))?
    {
        if field.name() != Some("file") || found {
            return Err(Error::bad("Send exactly one file."));
        }
        found = true;
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| Error::bad("Upload was interrupted."))?
        {
            if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
                return Err(Error(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Branding files must be at most 2 MiB.".into(),
                ));
            }
            bytes.extend_from_slice(&chunk);
        }
    }
    if bytes.is_empty() {
        return Err(Error::bad("Choose a non-empty file."));
    }
    let mut file = tokio::fs::File::create(&input.0).await?;
    file.write_all(&bytes).await?;
    file.sync_all().await?;
    crate::scanner::scan(&app, &input.0).await?;
    let mime = if kind == "font" {
        if !valid_font(&bytes) {
            return Err(Error(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Use a valid WOFF2 font smaller than 2 MiB.".into(),
            ));
        }
        "font/woff2"
    } else {
        let output = TempFile::new(&app);
        let metadata = processing::process(
            &app,
            &input.0,
            &output.0,
            &Transform {
                w: Some(if kind == "favicon" { 128 } else { 1024 }),
                format: Some("png".into()),
                ..Default::default()
            },
            true,
        )
        .await?;
        if metadata.frames > 1 {
            return Err(Error::bad("Use a static branding image."));
        }
        bytes = tokio::fs::read(&output.0).await?;
        "image/png"
    };
    if bytes.len() > 2 * 1024 * 1024 {
        return Err(Error::bad("The normalized branding asset exceeds 2 MiB."));
    }
    let id = Uuid::new_v4();
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(1280658753,2)")
        .execute(&mut *tx)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM brand_assets")
        .fetch_one(&mut *tx)
        .await?;
    if count >= 20 {
        return Err(Error::bad(
            "Remove an unused branding asset before uploading another (20 maximum).",
        ));
    }
    sqlx::query("INSERT INTO brand_assets(id,kind,mime,sha256,bytes) VALUES($1,$2,$3,$4,$5)")
        .bind(id)
        .bind(&kind)
        .bind(mime)
        .bind(hash(&bytes))
        .bind(bytes)
        .execute(&mut *tx)
        .await?;
    crate::operations::audit(
        &mut tx,
        user.id,
        None,
        &format!("Uploaded public {kind} branding asset"),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        json!({"id":id,"kind":kind,"url":format!("/api/v1/brand-assets/{id}")}),
    ))
}
pub async fn remove_asset(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let user = auth::write_user(&app, &h).await?;
    identity::permission(&app, &user, "admin:settings").await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(1280658753,2)")
        .execute(&mut *tx)
        .await?;
    let stored: Option<Value> =
        sqlx::query_scalar("SELECT value FROM brand_settings WHERE id=true")
            .fetch_optional(&mut *tx)
            .await?;
    let database = stored.map(serde_json::from_value::<Branding>).transpose()?;
    for brand in [Some(&app.config.branding), database.as_ref()]
        .into_iter()
        .flatten()
    {
        if [brand.logo, brand.favicon, brand.font].contains(&Some(id)) {
            return Err(Error::bad(
                "Replace this asset in branding settings before removing it.",
            ));
        }
    }
    let changed = sqlx::query("DELETE FROM brand_assets WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if changed == 0 {
        return Err(Error::missing());
    }
    crate::operations::audit(
        &mut tx,
        user.id,
        None,
        "Removed unused public branding asset",
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
pub async fn asset(State(app): State<App>, h: HeaderMap, Path(id): Path<Uuid>) -> Result<Response> {
    let (mime, sha, bytes): (String, String, Vec<u8>) =
        sqlx::query_as("SELECT mime,sha256,bytes FROM brand_assets WHERE id=$1")
            .bind(id)
            .fetch_optional(&app.db)
            .await?
            .ok_or_else(Error::missing)?;
    let tag = format!("\"{sha}\"");
    let mut response = if h.get("if-none-match").is_some_and(|v| v == tag.as_str()) {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        (StatusCode::OK, bytes).into_response()
    };
    response
        .headers_mut()
        .insert("content-type", mime.parse().map_err(Error::internal)?);
    response.headers_mut().insert("etag", tag.parse().unwrap());
    response
        .headers_mut()
        .insert("cache-control", "public, max-age=86400".parse().unwrap());
    Ok(response)
}
fn valid_font(bytes: &[u8]) -> bool {
    bytes.len() >= 48
        && &bytes[..4] == b"wOF2"
        && [b"OTTO".as_slice(), b"\0\x01\0\0".as_slice()].contains(&&bytes[4..8])
        && u32::from_be_bytes(bytes[8..12].try_into().unwrap()) as usize == bytes.len()
        && (1..=200).contains(&u16::from_be_bytes(bytes[12..14].try_into().unwrap()))
        && bytes[14..16] == [0, 0]
        && u32::from_be_bytes(bytes[16..20].try_into().unwrap()) <= 8 * 1024 * 1024
}
