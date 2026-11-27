use crate::{
    auth,
    error::{Error, Result},
    identity,
    media::{self, Image},
    processing::Transform,
    state::{hash, token, App},
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(sqlx::FromRow, Serialize)]
pub struct Share {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub image_id: String,
    pub label: String,
    #[serde(skip)]
    pub password_hash: Option<String>,
    pub allowed_users: Vec<Uuid>,
    pub max_views: Option<i64>,
    pub max_downloads: Option<i64>,
    pub views: i64,
    pub downloads: i64,
    pub show_metadata: bool,
    pub show_description: bool,
    pub allow_original: bool,
    pub allow_transform: bool,
    pub alias: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[sqlx(skip)]
    #[serde(skip)]
    pub owner: bool,
}
#[derive(Deserialize)]
pub struct ShareInput {
    pub image_id: String,
    pub label: Option<String>,
    pub expires_hours: Option<i32>,
    pub password: Option<String>,
    pub users: Option<Vec<String>>,
    pub max_views: Option<i64>,
    pub max_downloads: Option<i64>,
    pub show_metadata: Option<bool>,
    pub show_description: Option<bool>,
    pub allow_original: Option<bool>,
    pub allow_transform: Option<bool>,
    pub alias: Option<String>,
}
pub async fn create(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<ShareInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let im = media::own(&app, u.id, &p.image_id).await?;
    if im.deleted_at.is_some() || im.expires_at.is_some_and(|v| v <= Utc::now()) {
        return Err(Error::missing());
    }
    if p.expires_hours.is_some_and(|v| !(1..=8760).contains(&v))
        || p.label.as_ref().is_some_and(|v| v.len() > 120)
        || [p.max_views, p.max_downloads]
            .iter()
            .any(|v| v.is_some_and(|v| !(1..=1_000_000_000).contains(&v)))
    {
        return Err(Error::bad(
            "Check the label, expiration or positive link limits.",
        ));
    }
    auth::rate(&app, &format!("create-share:{}", u.id), 60, 60).await?;
    let raw = token();
    let id = Uuid::new_v4();
    let alias = p
        .alias
        .filter(|s| !s.trim().is_empty())
        .map(|v| v.to_ascii_lowercase())
        .unwrap_or_else(|| Uuid::new_v4().simple().to_string()[..12].into());
    if !(3..=64).contains(&alias.len())
        || !alias
            .bytes()
            .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'-' || v == b'_')
    {
        return Err(Error::bad(
            "Aliases use 3–64 lowercase letters, numbers, hyphens or underscores.",
        ));
    }
    let emails = p.users.unwrap_or_default();
    if emails.len() > 100 {
        return Err(Error::bad("Choose at most 100 accounts."));
    }
    let mut users = Vec::new();
    for email in emails {
        let user: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM users WHERE email=$1 AND NOT disabled AND approved AND email_verified",
        )
        .bind(email.trim().to_lowercase())
        .fetch_optional(&app.db)
        .await?;
        users.push(user.ok_or_else(|| Error::bad("One of the selected accounts is unavailable."))?);
    }
    users.sort();
    users.dedup();
    let password = if let Some(pass) = p.password.filter(|v| !v.is_empty()) {
        Some(identity::password_hash(pass).await?)
    } else {
        None
    };
    let mut tx = app.db.begin().await?;
    sqlx::query("INSERT INTO shares(id,owner_id,image_id,token_hash,label,expires_at,password_hash,allowed_users,max_views,max_downloads,show_metadata,show_description,allow_original,allow_transform,alias,token_cipher) VALUES($1,$2,$3,$4,$5,CASE WHEN $6::integer IS NULL THEN NULL ELSE now()+$6*interval '1 hour' END,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)").bind(id).bind(u.id).bind(&im.id).bind(hash(&raw)).bind(p.label.unwrap_or_default()).bind(p.expires_hours).bind(password).bind(users).bind(p.max_views).bind(p.max_downloads).bind(p.show_metadata.unwrap_or(false)).bind(p.show_description.unwrap_or(false)).bind(p.allow_original.unwrap_or(true)).bind(p.allow_transform.unwrap_or(true)).bind(&alias).bind(identity::seal(&app,&raw)?).execute(&mut *tx).await.map_err(|e|if e.as_database_error().is_some_and(|e|e.is_unique_violation()){Error::bad("That alias is already in use.")}else{e.into()})?;
    sqlx::query("INSERT INTO events(owner_id,image_id,kind,detail) VALUES($1,$2,'share','Created a share link')").bind(u.id).bind(&im.id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"id":id,"url":format!("{}/i/{}.{}?share={raw}",app.public_url,im.custom_slug.as_deref().unwrap_or(&im.id),im.extension),"viewer_url":format!("{}/view/{}?share={raw}",app.public_url,im.id),"short_url":format!("{}/s/{alias}",app.public_url),"alias":alias}),
    ))
}
pub async fn list(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT (to_jsonb(s)-'token_hash'-'token_cipher'-'password_hash')||jsonb_build_object('password_protected',s.password_hash IS NOT NULL,'title',i.title,'extension',i.extension,'visibility',i.visibility) FROM shares s JOIN images i ON i.id=s.image_id WHERE s.owner_id=$1 ORDER BY s.created_at DESC").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn revoke(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("UPDATE shares SET revoked_at=now() WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM share_unlocks WHERE share_id IN(SELECT id FROM shares WHERE id=$1 AND owner_id=$2)").bind(id).bind(u.id).execute(&mut *tx).await?;
    tx.commit().await?;
    app.event(u.id, None, "share", "Revoked a share link", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
pub async fn by_token(app: &App, raw: &str) -> Result<Share> {
    if raw.len() > 128 {
        return Err(Error::missing());
    }
    sqlx::query_as("SELECT s.* FROM shares s JOIN images i ON i.id=s.image_id JOIN users u ON u.id=s.owner_id WHERE s.token_hash=$1 AND s.revoked_at IS NULL AND (s.expires_at IS NULL OR s.expires_at>now()) AND i.deleted_at IS NULL AND (i.expires_at IS NULL OR i.expires_at>now()) AND NOT u.disabled AND u.approved AND u.email_verified").bind(hash(raw)).fetch_optional(&app.db).await?.ok_or_else(Error::missing)
}
pub async fn access(app: &App, h: &HeaderMap, image: &Image, raw: &str) -> Result<Share> {
    let mut share = by_token(app, raw).await?;
    if share.image_id != image.id {
        return Err(Error::missing());
    }
    let user = auth::user(app, h).await.ok();
    share.owner = user.as_ref().is_some_and(|u| u.id == share.owner_id);
    if share.owner {
        return Ok(share);
    }
    if !share.allowed_users.is_empty() {
        let user = user.ok_or_else(Error::unauthorized)?;
        if !share.allowed_users.contains(&user.id) {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "This link is restricted to selected accounts.".into(),
            ));
        }
    }
    if share.password_hash.is_some() {
        let name = format!("luma_share_{}=", share.id.simple());
        let raw = h
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').find_map(|p| p.trim().strip_prefix(&name)))
            .unwrap_or("");
        let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM share_unlocks WHERE share_id=$1 AND token_hash=$2 AND expires_at>now())").bind(share.id).bind(hash(raw)).fetch_one(&app.db).await?;
        if !valid {
            return Err(Error(
                StatusCode::UNAUTHORIZED,
                "Enter this share link’s password to continue.".into(),
            ));
        }
    }
    if share.max_views.is_some_and(|v| share.views >= v) {
        return Err(Error(
            StatusCode::GONE,
            "This link has reached its image request limit.".into(),
        ));
    }
    Ok(share)
}
pub fn prepare(share: &Share, im: &Image, t: &mut Transform, thumbnail: bool) -> Result<()> {
    if share.owner {
        return Ok(());
    }
    if t.download.unwrap_or(false) && share.max_downloads.is_some_and(|v| share.downloads >= v) {
        return Err(Error(
            StatusCode::GONE,
            "This link has reached its download limit.".into(),
        ));
    }
    if !thumbnail && !share.allow_transform && !t.is_original(&im.extension) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "This link does not permit image transformations.".into(),
        ));
    }
    if !share.allow_original && !thumbnail && t.is_original(&im.extension) {
        t.w = Some(im.width.min(1280) as u32);
        t.h = None;
        t.format = Some(if im.frames > 1 { "gif" } else { "webp" }.into());
    }
    if !share.allow_original && t.download.unwrap_or(false) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Original downloads are disabled for this link.".into(),
        ));
    }
    if !share.allow_original {
        let max = 1280u32;
        if t.w.is_some_and(|v| v > max)
            || t.h.is_some_and(|v| v > max)
            || t.scale.is_some_and(|v| v > 100)
        {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "This link allows previews up to 1280 pixels.".into(),
            ));
        }
        t.w = Some(t.w.unwrap_or(max).min(max));
        t.h = Some(t.h.unwrap_or(max).min(max));
        t.scale = None;
    }
    Ok(())
}
#[derive(Clone)]
pub struct PendingCount {
    pub id: Uuid,
    pub download: bool,
}
pub async fn count(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, s: PendingCount) -> Result<()> {
    let r=sqlx::query("UPDATE shares SET views=views+1,downloads=downloads+$2 WHERE id=$1 AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>now()) AND (max_views IS NULL OR views<max_views) AND ($2=0 OR max_downloads IS NULL OR downloads<max_downloads)").bind(s.id).bind(if s.download{1i64}else{0}).execute(&mut **tx).await?;
    if r.rows_affected() == 0 {
        return Err(Error(
            StatusCode::GONE,
            "This link is expired, revoked or has reached its limit.".into(),
        ));
    }
    Ok(())
}
#[derive(Deserialize)]
pub struct Capability {
    pub share: String,
}
pub async fn challenge(State(app): State<App>, Query(q): Query<Capability>) -> Result<Json<Value>> {
    let s = by_token(&app, &q.share).await?;
    Ok(Json(
        json!({"id":s.id,"password_required":s.password_hash.is_some(),"sign_in_required":!s.allowed_users.is_empty(),"alias":s.alias}),
    ))
}
#[derive(Deserialize)]
pub struct Unlock {
    pub share: String,
    pub password: String,
}
pub async fn unlock(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Unlock>,
) -> Result<(HeaderMap, Json<Value>)> {
    auth::csrf(&app, &h)?;
    let s = by_token(&app, &p.share).await?;
    auth::rate(&app, &format!("unlock:{}", s.id), 15, 900).await?;
    let ph = s
        .password_hash
        .ok_or_else(|| Error::bad("This link has no password."))?;
    let valid = tokio::task::spawn_blocking(move || {
        use argon2::{password_hash::PasswordHash, Argon2, PasswordVerifier};
        p.password.len() <= 128
            && PasswordHash::new(&ph).is_ok_and(|hash| {
                Argon2::default()
                    .verify_password(p.password.as_bytes(), &hash)
                    .is_ok()
            })
    })
    .await
    .map_err(Error::internal)?;
    if !valid {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Incorrect share password.".into(),
        ));
    }
    let raw = token();
    sqlx::query("INSERT INTO share_unlocks(token_hash,share_id) VALUES($1,$2)")
        .bind(hash(&raw))
        .bind(s.id)
        .execute(&app.db)
        .await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        format!(
            "luma_share_{}={raw}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400{}",
            s.id.simple(),
            if app.secure { "; Secure" } else { "" }
        )
        .parse()
        .map_err(Error::internal)?,
    );
    Ok((headers, Json(json!({"success":true}))))
}
pub async fn alias(
    State(app): State<App>,
    h: HeaderMap,
    Path(alias): Path<String>,
    Query(mut t): Query<Transform>,
) -> Result<Response> {
    let row:Option<(String,String,String)>=sqlx::query_as("SELECT s.token_cipher,i.id,i.extension FROM shares s JOIN images i ON i.id=s.image_id WHERE s.alias=$1 AND s.token_cipher IS NOT NULL").bind(alias).fetch_optional(&app.db).await?;
    let (cipher, id, ext) = row.ok_or_else(Error::missing)?;
    t.share = Some(identity::unseal(&app, &cipher)?);
    media::deliver(State(app), h, Path(format!("{id}.{ext}")), Query(t)).await
}

/// QR output is generated from a validated server-owned URL, never user SVG.
pub async fn qr(State(app): State<App>, h: HeaderMap, Path(id): Path<Uuid>) -> Result<Response> {
    use axum::response::IntoResponse;
    let u = auth::user(&app, &h).await?;
    let row:Option<(String,String)>=sqlx::query_as("SELECT image_id,token_cipher FROM shares WHERE id=$1 AND owner_id=$2 AND token_cipher IS NOT NULL AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>now())").bind(id).bind(u.id).fetch_optional(&app.db).await?;
    let (image, cipher) = row.ok_or_else(Error::missing)?;
    let raw = identity::unseal(&app, &cipher)?;
    let url = format!("{}/view/{image}?share={raw}", app.public_url);
    let code = qrcode::QrCode::new(url.as_bytes()).map_err(Error::internal)?;
    let svg = code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(256, 256)
        .build();
    Ok((
        [
            (header::CONTENT_TYPE, "image/svg+xml"),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        svg,
    )
        .into_response())
}
