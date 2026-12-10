use crate::{
    auth,
    error::{Error, Result},
    media,
    state::{hash, token, App},
};
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
#[derive(Deserialize)]
pub struct FolderInput {
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub color: Option<String>,
    #[serde(flatten)]
    pub details: crate::spaces::FolderDetails,
}
fn name(v: &str) -> Result<()> {
    if v.trim().is_empty()
        || v.len() > 120
        || v.contains('/')
        || v.contains('\\')
        || [".", ".."].contains(&v.trim())
        || v.chars().any(char::is_control)
    {
        return Err(Error::bad(
            "Names must be 1–120 characters without slashes.",
        ));
    }
    Ok(())
}
pub async fn folders(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',f.id,'name',f.name,'parent_id',f.parent_id,'color',f.color,'description',f.description,'icon',f.icon,'cover_image',f.cover_image,'pinned',f.pinned,'favorite',f.favorite,'defaults',f.defaults,'retention_days',f.retention_days,'count',(SELECT count(*) FROM images WHERE folder_id=f.id AND deleted_at IS NULL),'size',(SELECT COALESCE(sum(size),0) FROM images WHERE folder_id=f.id AND deleted_at IS NULL)) FROM folders f WHERE owner_id=$1 ORDER BY f.pinned DESC,f.favorite DESC,f.name").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn create_folder(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<FolderInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    name(&p.name)?;
    p.details.validate(&app, u.id).await?;
    media::folder_owned(&app, u.id, p.parent_id).await?;
    let max = crate::identity::Policy::load(&app).await?.max_folder_depth;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,17))")
        .bind(u.id.to_string())
        .execute(&mut *tx)
        .await?;
    let depth:i64=sqlx::query_scalar("WITH RECURSIVE parents AS (SELECT id,parent_id FROM folders WHERE id=$1 AND owner_id=$2 UNION ALL SELECT f.id,f.parent_id FROM folders f JOIN parents p ON f.id=p.parent_id) SELECT count(*) FROM parents").bind(p.parent_id).bind(u.id).fetch_one(&mut *tx).await?;
    if depth + 1 > max as i64 {
        return Err(Error::bad("Folder nesting limit exceeded."));
    }
    let id = Uuid::new_v4();
    let color = p.color.unwrap_or("#b7a1ff".into());
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err(Error::bad("Invalid folder color."));
    }
    sqlx::query("INSERT INTO folders(id,owner_id,parent_id,name,color) VALUES($1,$2,$3,$4,$5)")
        .bind(id)
        .bind(u.id)
        .bind(p.parent_id)
        .bind(p.name.trim())
        .bind(&color)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            if e.as_database_error()
                .is_some_and(|e| e.is_unique_violation())
            {
                Error::bad("A folder with this name already exists here.")
            } else {
                Error::from(e)
            }
        })?;
    p.details.save(&mut tx, id).await?;
    tx.commit().await?;
    app.event(u.id, None, "folder", &format!("Created {}", p.name), 0)
        .await;
    Ok(Json(
        json!({"id":id,"name":p.name,"parent_id":p.parent_id,"color":color}),
    ))
}
pub async fn update_folder(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<FolderInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    media::folder_owned(&app, u.id, Some(id)).await?;
    media::folder_owned(&app, u.id, p.parent_id).await?;
    name(&p.name)?;
    p.details.validate(&app, u.id).await?;
    if p.color.as_ref().is_some_and(|c| {
        c.len() != 7 || !c.starts_with('#') || !c[1..].chars().all(|v| v.is_ascii_hexdigit())
    }) {
        return Err(Error::bad("Invalid folder color."));
    }
    let max = crate::identity::Policy::load(&app).await?.max_folder_depth;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,17))")
        .bind(u.id.to_string())
        .execute(&mut *tx)
        .await?;
    let cycle:bool=sqlx::query_scalar("WITH RECURSIVE descendants AS (SELECT id FROM folders WHERE id=$1 UNION ALL SELECT f.id FROM folders f JOIN descendants d ON f.parent_id=d.id) SELECT EXISTS(SELECT 1 FROM descendants WHERE id=$2)").bind(id).bind(p.parent_id).fetch_one(&mut *tx).await?;
    if cycle {
        return Err(Error::bad("A folder cannot be moved inside itself."));
    }
    let depth:i64=sqlx::query_scalar("WITH RECURSIVE parents AS (SELECT id,parent_id FROM folders WHERE id=$1 AND owner_id=$2 UNION ALL SELECT f.id,f.parent_id FROM folders f JOIN parents p ON f.id=p.parent_id) SELECT count(*) FROM parents").bind(p.parent_id).bind(u.id).fetch_one(&mut *tx).await?;
    let subtree:i64=sqlx::query_scalar("WITH RECURSIVE children AS (SELECT id,1::bigint AS depth FROM folders WHERE id=$1 UNION ALL SELECT f.id,c.depth+1 FROM folders f JOIN children c ON f.parent_id=c.id) SELECT COALESCE(max(depth),0) FROM children").bind(id).fetch_one(&mut *tx).await?;
    if depth + subtree > max as i64 {
        return Err(Error::bad(
            "Moving this folder would exceed the nesting limit.",
        ));
    }
    sqlx::query("UPDATE folders SET name=$1,parent_id=$2,color=COALESCE($5,color) WHERE id=$3 AND owner_id=$4")
        .bind(p.name.trim())
        .bind(p.parent_id)
        .bind(id)
        .bind(u.id)
        .bind(p.color)
        .execute(&mut *tx)
        .await?;
    p.details.save(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
pub async fn delete_folder(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    media::folder_owned(&app, u.id, Some(id)).await?;
    sqlx::query("DELETE FROM folders WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await
        .map_err(|_| {
            Error::bad(
                "Move child folders and reroute upload profiles before deleting this folder.",
            )
        })?;
    Ok(Json(json!({"success":true})))
}
pub async fn collections(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let mut rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',c.id,'name',c.name,'description',c.description,'rules',c.rules,'pinned',c.pinned,'cover_image',c.cover_image,'count',(SELECT count(*) FROM collection_images ci JOIN images i ON i.id=ci.image_id WHERE ci.collection_id=c.id AND i.deleted_at IS NULL),'cover',COALESCE((SELECT id||'.'||extension FROM images WHERE id=c.cover_image AND deleted_at IS NULL),(SELECT i.id||'.'||i.extension FROM collection_images ci JOIN images i ON i.id=ci.image_id WHERE ci.collection_id=c.id AND i.deleted_at IS NULL ORDER BY i.created_at DESC LIMIT 1))) FROM collections c WHERE owner_id=$1 ORDER BY c.pinned DESC,c.name").bind(u.id).fetch_all(&app.db).await?;
    for row in &mut rows {
        if !row["rules"].is_null() {
            let q: media::Listing =
                serde_json::from_value(row["rules"].clone()).map_err(Error::internal)?;
            let count: i64 = crate::library::query(&q, u.id, "SELECT count(*)", None)
                .build_query_scalar()
                .fetch_one(&app.db)
                .await?;
            row["count"] = json!(count);
            if row["cover_image"].is_null() {
                let mut query =
                    crate::library::query(&q, u.id, "SELECT i.id||'.'||i.extension", None);
                query.push(" ORDER BY i.created_at DESC LIMIT 1");
                let cover: Option<String> =
                    query.build_query_scalar().fetch_optional(&app.db).await?;
                row["cover"] = json!(cover);
            }
        }
    }
    Ok(Json(json!(rows)))
}
pub async fn create_collection(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<crate::spaces::CollectionEdit>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    crate::spaces::validate_collection(&app, u.id, &p).await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO collections(id,owner_id,name,description,rules,cover_image,pinned) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(id).bind(u.id).bind(p.name.trim()).bind(p.description).bind(p.rules.map(|v|json!(v))).bind(p.cover_image).bind(p.pinned).execute(&app.db).await?;
    Ok(Json(json!({"id":id})))
}
pub async fn delete_collection(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    media::collection_owned(&app, u.id, Some(id)).await?;
    sqlx::query("DELETE FROM collections WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    Ok(Json(json!({"success":true})))
}
#[derive(Deserialize)]
pub struct Membership {
    pub image_ids: Vec<String>,
    pub remove: Option<bool>,
}
pub async fn membership(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<Membership>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    media::collection_owned(&app, u.id, Some(id)).await?;
    if crate::spaces::smart_rules(&app, u.id, Some(id))
        .await?
        .is_some()
    {
        return Err(Error::bad(
            "Smart collection membership is determined by its rules.",
        ));
    }
    if p.image_ids.len() > 100 {
        return Err(Error::bad("Select up to 100 images."));
    }
    let mut tx = app.db.begin().await?;
    for image in &p.image_ids {
        media::own(&app, u.id, image).await?;
        if p.remove.unwrap_or(false) {
            sqlx::query("DELETE FROM collection_images WHERE collection_id=$1 AND image_id=$2")
                .bind(id)
                .bind(image)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query("INSERT INTO collection_images(collection_id,image_id) VALUES($1,$2) ON CONFLICT DO NOTHING").bind(id).bind(image).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Profile {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub name: String,
    pub folder_id: Option<Uuid>,
    pub collection_id: Option<Uuid>,
    pub visibility: String,
    pub tags: Vec<String>,
    pub date_routing: String,
    pub expires_hours: Option<i32>,
    pub max_size: i64,
    pub revoked_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub upload_count: i64,
    pub created_at: DateTime<Utc>,
    pub options: Value,
}
#[derive(Deserialize)]
pub struct ProfileInput {
    pub name: String,
    pub folder_id: Option<Uuid>,
    pub collection_id: Option<Uuid>,
    pub visibility: String,
    pub tags: Vec<String>,
    pub date_routing: String,
    pub expires_hours: Option<i32>,
    pub max_size: Option<i64>,
    pub options: Option<crate::sharex::ProfileOptions>,
}
async fn validate_profile(app: &App, owner: Uuid, p: &ProfileInput) -> Result<()> {
    name(&p.name)?;
    media::visibility(&p.visibility)?;
    media::folder_owned(app, owner, p.folder_id).await?;
    media::collection_owned(app, owner, p.collection_id).await?;
    if !["none", "year", "month", "monthname", "day"].contains(&p.date_routing.as_str())
        || p.expires_hours.is_some_and(|v| !(1..=8760).contains(&v))
        || p.tags.len() > 30
        || p.tags.iter().any(|s| s.len() > 40)
    {
        return Err(Error::bad("Invalid upload profile settings."));
    }
    if p.max_size
        .is_some_and(|v| v < 1024 || v > app.config.uploads.max_file_bytes)
    {
        return Err(Error::bad(
            "Profile size limit must be within the instance upload limit.",
        ));
    }
    if let Some(options) = &p.options {
        options.validate(app, owner).await?;
    }
    Ok(())
}
pub(crate) fn sxcu(
    app: &App,
    name: &str,
    token: &str,
    options: &crate::sharex::ProfileOptions,
) -> Value {
    let mut config = json!({"Version":"17.0.0","Name":format!("Luma · {name}"),"DestinationType":"ImageUploader","RequestMethod":"POST","RequestURL":format!("{}/api/v1/upload",app.public_url),"Headers":{"Authorization":format!("Bearer {token}")},"Body":"MultipartFormData","FileFormName":"file","URL":"{json:url}","ThumbnailURL":"{json:thumbnail_url}","ErrorMessage":"{json:error}"});
    if !options.metadata.is_empty() {
        config["Arguments"] =
            json!({"metadata":serde_json::to_string(&options.metadata).unwrap_or_default()});
    }
    config["DestinationType"] = json!("ImageUploader, FileUploader");
    config
}
pub async fn profiles(State(app): State<App>, h: HeaderMap) -> Result<Json<Vec<Profile>>> {
    let u = auth::user(&app, &h).await?;
    Ok(Json(
        sqlx::query_as("SELECT * FROM profiles WHERE owner_id=$1 ORDER BY created_at DESC")
            .bind(u.id)
            .fetch_all(&app.db)
            .await?,
    ))
}
pub async fn create_profile(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<ProfileInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    validate_profile(&app, u.id, &p).await?;
    let id = Uuid::new_v4();
    let raw = token();
    let options = p.options.unwrap_or_default();
    sqlx::query("INSERT INTO profiles(id,owner_id,name,folder_id,collection_id,token_hash,visibility,tags,date_routing,expires_hours,max_size,options) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)").bind(id).bind(u.id).bind(&p.name).bind(p.folder_id).bind(p.collection_id).bind(hash(&raw)).bind(p.visibility).bind(p.tags).bind(p.date_routing).bind(p.expires_hours).bind(p.max_size.unwrap_or(app.config.uploads.max_file_bytes)).bind(json!(options)).execute(&app.db).await?;
    app.event(u.id, None, "profile", &format!("Created {}", p.name), 0)
        .await;
    Ok(Json(
        json!({"id":id,"token":raw,"sxcu":sxcu(&app,&p.name,&raw,&options)}),
    ))
}
pub async fn update_profile(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<ProfileInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    validate_profile(&app, u.id, &p).await?;
    let r=sqlx::query("UPDATE profiles SET name=$1,folder_id=$2,collection_id=$3,visibility=$4,tags=$5,date_routing=$6,expires_hours=$7,max_size=COALESCE($10,max_size),options=COALESCE($11,options) WHERE id=$8 AND owner_id=$9").bind(p.name).bind(p.folder_id).bind(p.collection_id).bind(p.visibility).bind(p.tags).bind(p.date_routing).bind(p.expires_hours).bind(id).bind(u.id).bind(p.max_size).bind(p.options.map(|o|json!(o))).execute(&app.db).await?;
    if r.rows_affected() == 0 {
        return Err(Error::missing());
    }
    Ok(Json(json!({"success":true})))
}
pub async fn rotate_profile(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    let raw = token();
    let record:Option<(String,Value)>=sqlx::query_as("UPDATE profiles SET token_hash=$1,revoked_at=NULL WHERE id=$2 AND owner_id=$3 RETURNING name,options").bind(hash(&raw)).bind(id).bind(u.id).fetch_optional(&app.db).await?;
    let (name, options) = record.ok_or_else(Error::missing)?;
    let options = serde_json::from_value(options).map_err(Error::internal)?;
    app.event(u.id, None, "profile", "Rotated an upload token", 0)
        .await;
    Ok(Json(
        json!({"token":raw,"sxcu":sxcu(&app,&name,&raw,&options)}),
    ))
}
pub async fn revoke_profile(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    sqlx::query("UPDATE profiles SET revoked_at=now() WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    app.event(u.id, None, "profile", "Revoked an upload token", 0)
        .await;
    Ok(Json(json!({"success":true})))
}
pub async fn route_folder(app: &App, p: &Profile) -> Result<Option<Uuid>> {
    let format = match p.date_routing.as_str() {
        "year" => "%Y",
        "month" => "%Y/%m",
        "monthname" => "%Y/%B",
        "day" => "%Y/%m/%d",
        _ => "",
    };
    crate::uploads::route_path(
        app,
        p.owner_id,
        p.folder_id,
        &Utc::now().format(format).to_string(),
    )
    .await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_names() {
        assert!(name("Screenshots").is_ok());
        assert!(name("../foo").is_err());
        assert!(name("").is_err());
    }
}
