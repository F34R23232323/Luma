use crate::{
    auth,
    error::{Error, Result},
    identity, library,
    media::{self, Image, Listing},
    spaces,
    state::{hash, token, App},
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(sqlx::FromRow, Serialize)]
pub struct Album {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub folder_id: Option<Uuid>,
    pub collection_id: Option<Uuid>,
    pub title: String,
    pub description: String,
    pub alias: String,
    #[serde(skip)]
    pub password_hash: Option<String>,
    pub cover_image: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}
#[derive(Deserialize)]
pub struct Input {
    pub folder_id: Option<Uuid>,
    pub collection_id: Option<Uuid>,
    pub title: String,
    pub description: Option<String>,
    pub alias: Option<String>,
    pub password: Option<String>,
    pub cover_image: Option<String>,
    pub expires_hours: Option<i32>,
}
pub async fn create(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Input>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "share").await?;
    if p.folder_id.is_some() == p.collection_id.is_some() {
        return Err(Error::bad("Choose one folder or collection."));
    }
    media::folder_owned(&app, u.id, p.folder_id).await?;
    media::collection_owned(&app, u.id, p.collection_id).await?;
    let title = p.title.trim();
    let description = p.description.unwrap_or_default();
    if title.is_empty()
        || title.len() > 120
        || title.chars().any(char::is_control)
        || description.len() > 2000
        || p.expires_hours.is_some_and(|v| !(1..=8760).contains(&v))
    {
        return Err(Error::bad(
            "Check the album title, description or expiration.",
        ));
    }
    if let Some(cover) = &p.cover_image {
        let image = media::own(&app, u.id, cover).await?;
        if image.moderation_blocked || image.deleted_at.is_some() {
            return Err(Error::bad("Choose an active cover image."));
        }
    }
    let alias = p
        .alias
        .filter(|v| !v.trim().is_empty())
        .map(|v| v.to_ascii_lowercase())
        .unwrap_or_else(|| Uuid::new_v4().simple().to_string());
    if !(3..=64).contains(&alias.len())
        || !alias
            .bytes()
            .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'-' || v == b'_')
    {
        return Err(Error::bad(
            "Album aliases use 3–64 lowercase letters, digits, hyphens or underscores.",
        ));
    }
    let password = if let Some(pass) = p.password.filter(|v| !v.is_empty()) {
        Some(identity::password_hash(pass).await?)
    } else {
        None
    };
    auth::rate(&app, &format!("album-create:{}", u.id), 30, 60).await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO albums(id,owner_id,folder_id,collection_id,title,description,alias,password_hash,cover_image,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,CASE WHEN $10::integer IS NULL THEN NULL ELSE now()+$10*interval '1 hour' END)").bind(id).bind(u.id).bind(p.folder_id).bind(p.collection_id).bind(title).bind(description).bind(&alias).bind(password).bind(p.cover_image).bind(p.expires_hours).execute(&app.db).await.map_err(|e|if e.as_database_error().is_some_and(|v|v.is_unique_violation()){Error::bad("That album alias is already in use.")}else{e.into()})?;
    app.event(u.id, None, "share", "Published an album", 0)
        .await;
    Ok(Json(
        json!({"id":id,"alias":alias,"url":format!("{}/album/{alias}",app.public_url)}),
    ))
}
pub async fn list(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "share").await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT (to_jsonb(a)-'password_hash')||jsonb_build_object('password_protected',password_hash IS NOT NULL) FROM albums a WHERE owner_id=$1 ORDER BY created_at DESC").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn revoke(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "share").await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("UPDATE albums SET revoked_at=now() WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM album_unlocks WHERE album_id IN(SELECT id FROM albums WHERE id=$1 AND owner_id=$2)").bind(id).bind(u.id).execute(&mut *tx).await?;
    tx.commit().await?;
    app.event(u.id, None, "share", "Revoked an album", 0).await;
    Ok(Json(json!({"success":true})))
}
async fn get(app: &App, alias: &str) -> Result<Album> {
    if alias.len() > 64 {
        return Err(Error::missing());
    }
    sqlx::query_as("SELECT a.* FROM albums a JOIN users u ON u.id=a.owner_id WHERE a.alias=$1 AND a.revoked_at IS NULL AND (a.expires_at IS NULL OR a.expires_at>now()) AND NOT u.disabled AND u.approved AND u.email_verified").bind(alias).fetch_optional(&app.db).await?.ok_or_else(Error::missing)
}
async fn unlocked(app: &App, h: &HeaderMap, album: &Album) -> Result<bool> {
    if album.password_hash.is_none() {
        return Ok(true);
    }
    if auth::user(app, h)
        .await
        .ok()
        .is_some_and(|u| u.id == album.owner_id)
    {
        return Ok(true);
    }
    let name = format!("luma_album_{}=", album.id.simple());
    let raw = h
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').find_map(|s| s.trim().strip_prefix(&name)))
        .unwrap_or("");
    Ok(sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM album_unlocks WHERE album_id=$1 AND token_hash=$2 AND expires_at>now())").bind(album.id).bind(hash(raw)).fetch_one(&app.db).await?)
}
async fn query(
    app: &App,
    album: &Album,
    select: &str,
) -> Result<sqlx::QueryBuilder<sqlx::Postgres>> {
    let rules = spaces::smart_rules(app, album.owner_id, album.collection_id).await?;
    let filters = rules.unwrap_or(Listing {
        collection: album.collection_id,
        ..Default::default()
    });
    let mut q = library::query(&filters, album.owner_id, select, None);
    q.push(" AND NOT i.moderation_blocked AND (i.expires_at IS NULL OR i.expires_at>now())");
    if let Some(folder) = album.folder_id {
        q.push(" AND i.folder_id IN(WITH RECURSIVE descendants AS(SELECT id FROM folders WHERE id=").push_bind(folder).push(" AND owner_id=").push_bind(album.owner_id).push(" UNION ALL SELECT f.id FROM folders f JOIN descendants d ON f.parent_id=d.id WHERE f.owner_id=").push_bind(album.owner_id).push(") SELECT id FROM descendants)");
    }
    Ok(q)
}
pub async fn access(app: &App, h: &HeaderMap, image: &Image, alias: &str) -> Result<()> {
    let album = get(app, alias).await?;
    if album.owner_id != image.owner_id {
        return Err(Error::missing());
    }
    if !unlocked(app, h, &album).await? {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "Enter this album’s password to continue.".into(),
        ));
    }
    if album.cover_image.as_deref() == Some(image.id.as_str()) {
        return Ok(());
    }
    let mut q = query(app, &album, "SELECT 1").await?;
    q.push(" AND i.id=").push_bind(image.id.clone());
    let exists: Option<i32> = q.build_query_scalar().fetch_optional(&app.db).await?;
    if exists.is_none() {
        return Err(Error::missing());
    }
    Ok(())
}
#[derive(Deserialize, Default)]
pub struct Page {
    #[serde(default)]
    pub page: i64,
}
pub async fn public(
    State(app): State<App>,
    h: HeaderMap,
    Path(alias): Path<String>,
    Query(p): Query<Page>,
) -> Result<Json<Value>> {
    let album = get(&app, &alias).await?;
    auth::rate(&app, &format!("album-view:{}", album.id), 600, 60).await?;
    if !unlocked(&app, &h, &album).await? {
        return Ok(Json(json!({"locked":true,"password_required":true})));
    }
    let mut q=query(&app,&album,"SELECT jsonb_build_object('id',i.id,'title',i.title,'extension',i.extension,'width',i.width,'height',i.height,'size',i.size)").await?;
    q.push(" ORDER BY i.pinned DESC,i.created_at DESC LIMIT 61 OFFSET ")
        .push_bind(p.page.clamp(0, 100000) * 60);
    let mut images: Vec<Value> = q.build_query_scalar().fetch_all(&app.db).await?;
    let has_more = images.len() > 60;
    images.truncate(60);
    // A cover has an explicit owner-approved grant, independent of collection membership.
    let cover = if let Some(id) = &album.cover_image {
        sqlx::query_scalar::<_,String>("SELECT id FROM images WHERE id=$1 AND NOT moderation_blocked AND deleted_at IS NULL AND (expires_at IS NULL OR expires_at>now())").bind(id).fetch_optional(&app.db).await?
    } else {
        None
    };
    Ok(Json(
        json!({"locked":false,"album":{"title":album.title,"description":album.description,"alias":alias,"cover_image":cover},"images":images,"page":p.page.clamp(0,100000),"has_more":has_more}),
    ))
}
#[derive(Deserialize)]
pub struct Password {
    pub password: String,
}
pub async fn unlock(
    State(app): State<App>,
    h: HeaderMap,
    Path(alias): Path<String>,
    Json(p): Json<Password>,
) -> Result<(HeaderMap, Json<Value>)> {
    auth::csrf(&app, &h)?;
    let album = get(&app, &alias).await?;
    let ph = album
        .password_hash
        .ok_or_else(|| Error::bad("This album has no password."))?;
    auth::rate(&app, &format!("album-unlock:{}", album.id), 15, 900).await?;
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
            "Incorrect album password.".into(),
        ));
    }
    let raw = token();
    sqlx::query("INSERT INTO album_unlocks(token_hash,album_id) VALUES($1,$2)")
        .bind(hash(&raw))
        .bind(album.id)
        .execute(&app.db)
        .await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        format!(
            "luma_album_{}={raw}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400{}",
            album.id.simple(),
            if app.secure { "; Secure" } else { "" }
        )
        .parse()
        .map_err(Error::internal)?,
    );
    Ok((headers, Json(json!({"success":true}))))
}
