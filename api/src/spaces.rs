use crate::{
    auth,
    error::{Error, Result},
    library,
    media::{self, Image, Listing},
    state::App,
    uploads::{Options, TempFile},
};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use object_store::ObjectStoreExt;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Default, Deserialize)]
pub struct FolderDetails {
    pub description: Option<String>,
    pub icon: Option<String>,
    pub cover_image: Option<String>,
    pub clear_cover: Option<bool>,
    pub pinned: Option<bool>,
    pub favorite: Option<bool>,
    pub defaults: Option<Value>,
    pub retention_days: Option<i32>,
    pub clear_retention: Option<bool>,
}
impl FolderDetails {
    pub async fn validate(&self, app: &App, owner: Uuid) -> Result<()> {
        if self.description.as_ref().is_some_and(|s| s.len() > 2000)
            || self.icon.as_ref().is_some_and(|s| {
                ![
                    "folder",
                    "camera",
                    "image",
                    "code",
                    "star",
                    "heart",
                    "collections",
                    "brush",
                ]
                .contains(&s.as_str())
            })
            || self
                .retention_days
                .is_some_and(|n| !(1..=3650).contains(&n))
        {
            return Err(Error::bad(
                "Invalid folder description, icon or retention period.",
            ));
        }
        if let Some(id) = &self.cover_image {
            let im = media::own(app, owner, id).await?;
            if im.moderation_blocked || im.deleted_at.is_some() {
                return Err(Error::bad("Choose an image outside the trash."));
            }
        }
        if let Some(defaults) = &self.defaults {
            let fields = defaults
                .as_object()
                .ok_or_else(|| Error::bad("Folder defaults must be an object."))?;
            if fields.keys().any(|k| {
                ![
                    "visibility",
                    "tags",
                    "format",
                    "quality",
                    "filename_pattern",
                    "expires_hours",
                    "duplicates",
                    "retain_metadata",
                    "collection",
                ]
                .contains(&k.as_str())
            }) {
                return Err(Error::bad("Unsupported folder upload default."));
            }
            let options: Options = serde_json::from_value(defaults.clone())
                .map_err(|_| Error::bad("Invalid folder upload defaults."))?;
            options.validate(app, owner).await?;
        }
        Ok(())
    }
    pub async fn save(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        id: Uuid,
    ) -> Result<()> {
        sqlx::query("UPDATE folders SET description=COALESCE($2,description),icon=COALESCE($3,icon),cover_image=CASE WHEN $5 THEN NULL ELSE COALESCE($4,cover_image) END,pinned=COALESCE($6,pinned),favorite=COALESCE($7,favorite),defaults=COALESCE($8,defaults),retention_days=CASE WHEN $10 THEN NULL ELSE COALESCE($9,retention_days) END WHERE id=$1")
   .bind(id).bind(&self.description).bind(&self.icon).bind(&self.cover_image).bind(self.clear_cover.unwrap_or(false)).bind(self.pinned).bind(self.favorite).bind(&self.defaults).bind(self.retention_days).bind(self.clear_retention.unwrap_or(false)).execute(&mut **tx).await?;
        Ok(())
    }
}
pub async fn folder_defaults(
    app: &App,
    owner: Uuid,
    folder: Option<Uuid>,
    options: Options,
) -> Result<Options> {
    if !options.use_folder_defaults || folder.is_none() {
        return Ok(options);
    }
    let rules:Vec<Value>=sqlx::query_scalar("WITH RECURSIVE ancestors AS (SELECT id,parent_id,defaults,0 AS depth FROM folders WHERE id=$1 AND owner_id=$2 UNION ALL SELECT f.id,f.parent_id,f.defaults,a.depth+1 FROM folders f JOIN ancestors a ON f.id=a.parent_id WHERE f.owner_id=$2) SELECT defaults FROM ancestors ORDER BY depth DESC").bind(folder).bind(owner).fetch_all(&app.db).await?;
    let mut merged = serde_json::to_value(options).map_err(Error::internal)?;
    for rule in rules {
        if let Some(fields) = rule.as_object() {
            for (k, v) in fields {
                merged[k] = v.clone();
            }
        }
    }
    let result: Options = serde_json::from_value(merged).map_err(Error::internal)?;
    result.validate(app, owner).await?;
    Ok(result)
}
pub async fn folder_access(app: &App, viewer: Uuid, folder: Option<Uuid>) -> Result<bool> {
    let allowed:bool=sqlx::query_scalar("WITH RECURSIVE ancestors AS (SELECT id,parent_id FROM folders WHERE id=$1 UNION ALL SELECT f.id,f.parent_id FROM folders f JOIN ancestors a ON f.id=a.parent_id) SELECT EXISTS(SELECT 1 FROM folder_permissions p JOIN ancestors a ON p.folder_id=a.id WHERE p.user_id=$2)").bind(folder).bind(viewer).fetch_one(&app.db).await?;
    Ok(allowed)
}
pub async fn permissions(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    media::folder_owned(&app, u.id, Some(id)).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',u.id,'name',u.name,'email',u.email) FROM folder_permissions p JOIN users u ON u.id=p.user_id WHERE p.folder_id=$1 ORDER BY u.name").bind(id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
#[derive(Deserialize)]
pub struct PermissionInput {
    email: String,
    #[serde(default)]
    remove: bool,
}
pub async fn set_permission(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<PermissionInput>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "share").await?;
    media::folder_owned(&app, u.id, Some(id)).await?;
    let other: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM users WHERE email=$1 AND NOT disabled AND approved AND email_verified",
    )
    .bind(p.email.trim().to_lowercase())
    .fetch_optional(&app.db)
    .await?;
    let other = other.ok_or_else(|| Error::bad("Choose an active account on this server."))?;
    if other == u.id {
        return Err(Error::bad("You already own this folder."));
    }
    if p.remove {
        sqlx::query("DELETE FROM folder_permissions WHERE folder_id=$1 AND user_id=$2")
            .bind(id)
            .bind(other)
            .execute(&app.db)
            .await?;
    } else {
        sqlx::query("INSERT INTO folder_permissions(folder_id,user_id) VALUES($1,$2) ON CONFLICT DO NOTHING").bind(id).bind(other).execute(&app.db).await?;
    }
    app.event(
        u.id,
        None,
        "folder",
        if p.remove {
            "Revoked folder access"
        } else {
            "Granted folder access"
        },
        0,
    )
    .await;
    Ok(Json(json!({"success":true})))
}
pub async fn shared_folders(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("WITH RECURSIVE shared AS (SELECT f.id FROM folders f JOIN folder_permissions p ON p.folder_id=f.id WHERE p.user_id=$1 UNION SELECT f.id FROM folders f JOIN shared s ON f.parent_id=s.id) SELECT jsonb_build_object('id',f.id,'name',f.name,'parent_id',f.parent_id,'description',f.description,'color',f.color,'icon',f.icon,'owner',u.name,'count',(SELECT count(*) FROM images WHERE folder_id=f.id AND NOT moderation_blocked AND deleted_at IS NULL AND (expires_at IS NULL OR expires_at>now()))) FROM folders f JOIN shared s ON s.id=f.id JOIN users u ON u.id=f.owner_id WHERE NOT u.disabled AND u.approved AND u.email_verified ORDER BY f.name").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn shared_images(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(q): Query<Listing>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    if !folder_access(&app, u.id, Some(id)).await? {
        return Err(Error::missing());
    }
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',i.id,'title',i.title,'extension',i.extension,'width',i.width,'height',i.height,'size',i.size,'description',i.description) FROM images i JOIN users u ON u.id=i.owner_id WHERE i.folder_id=$1 AND NOT i.moderation_blocked AND i.deleted_at IS NULL AND (i.expires_at IS NULL OR i.expires_at>now()) AND NOT u.disabled AND u.approved AND u.email_verified ORDER BY i.created_at DESC LIMIT 100 OFFSET $2").bind(id).bind(q.page.clamp(0,100000)*100).fetch_all(&app.db).await?;
    Ok(Json(json!({"images":rows,"page":q.page.max(0)})))
}

#[derive(Deserialize)]
pub struct CollectionEdit {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub rules: Option<Listing>,
    pub cover_image: Option<String>,
    #[serde(default)]
    pub pinned: bool,
}
pub async fn validate_collection(app: &App, owner: Uuid, p: &CollectionEdit) -> Result<()> {
    if p.name.trim().is_empty()
        || p.name.len() > 120
        || p.description.len() > 2000
        || p.name.chars().any(char::is_control)
    {
        return Err(Error::bad(
            "Use a collection name of 1–120 characters and a description up to 2,000 characters.",
        ));
    }
    if let Some(id) = &p.cover_image {
        media::own(app, owner, id).await?;
    }
    if let Some(q) = &p.rules {
        library::validate(q)?;
        if q.collection.is_some() || q.trash || q.similar.is_some() {
            return Err(Error::bad("Smart collections cannot reference another collection, the trash or a similarity search."));
        }
        media::folder_owned(app, owner, q.folder).await?;
    }
    Ok(())
}
pub async fn update_collection(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(p): Json<CollectionEdit>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    media::collection_owned(&app, u.id, Some(id)).await?;
    validate_collection(&app, u.id, &p).await?;
    sqlx::query("UPDATE collections SET name=$1,description=$2,rules=$3,cover_image=$4,pinned=$5 WHERE id=$6 AND owner_id=$7").bind(p.name.trim()).bind(p.description).bind(p.rules.map(|q|json!(q))).bind(p.cover_image).bind(p.pinned).bind(id).bind(u.id).execute(&app.db).await?;
    Ok(Json(json!({"success":true})))
}
pub async fn smart_rules(app: &App, owner: Uuid, id: Option<Uuid>) -> Result<Option<Listing>> {
    if let Some(id) = id {
        media::collection_owned(app, owner, Some(id)).await?;
        let rules: Option<Value> =
            sqlx::query_scalar("SELECT rules FROM collections WHERE id=$1 AND owner_id=$2")
                .bind(id)
                .bind(owner)
                .fetch_one(&app.db)
                .await?;
        rules
            .map(|v| serde_json::from_value(v).map_err(Error::internal))
            .transpose()
    } else {
        Ok(None)
    }
}

pub async fn folder_archive(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let u = auth::user(&app, &h).await?;
    media::folder_owned(&app, u.id, Some(id)).await?;
    let rows:Vec<Image>=sqlx::query_as("WITH RECURSIVE descendants AS (SELECT id FROM folders WHERE id=$1 AND owner_id=$2 UNION ALL SELECT f.id FROM folders f JOIN descendants d ON f.parent_id=d.id WHERE f.owner_id=$2) SELECT i.* FROM images i JOIN descendants d ON d.id=i.folder_id WHERE i.owner_id=$2 AND NOT i.moderation_blocked AND i.deleted_at IS NULL AND (i.expires_at IS NULL OR i.expires_at>now()) ORDER BY i.folder_id,i.created_at LIMIT 501").bind(id).bind(u.id).fetch_all(&app.db).await?;
    archive(&app, u.id, rows, "folder").await
}
pub async fn collection_archive(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let u = auth::user(&app, &h).await?;
    let rules = smart_rules(&app, u.id, Some(id)).await?;
    let q = rules.unwrap_or(Listing {
        collection: Some(id),
        ..Default::default()
    });
    let mut query = library::query(&q, u.id, "SELECT i.*", None);
    query.push(" AND (i.expires_at IS NULL OR i.expires_at>now()) ORDER BY i.created_at LIMIT 501");
    let rows = query.build_query_as::<Image>().fetch_all(&app.db).await?;
    archive(&app, u.id, rows, "collection").await
}
pub async fn account_archive(State(app): State<App>, h: HeaderMap) -> Result<Response> {
    let u = auth::user(&app, &h).await?;
    crate::identity::permission(&app, &u, "library").await?;
    let rows:Vec<Image>=sqlx::query_as("SELECT * FROM images WHERE owner_id=$1 AND NOT moderation_blocked AND deleted_at IS NULL ORDER BY created_at LIMIT 501").bind(u.id).fetch_all(&app.db).await?;
    archive(&app, u.id, rows, "library").await
}
async fn archive(app: &App, owner: Uuid, rows: Vec<Image>, label: &str) -> Result<Response> {
    use std::io::Write;
    use tokio::io::AsyncReadExt;
    let rows: Vec<Image> = rows.into_iter().filter(|i| !i.moderation_blocked).collect();
    let ids: Vec<String> = rows.iter().map(|i| i.id.clone()).collect();
    let versions: Vec<crate::versions::Version> = sqlx::query_as("SELECT * FROM image_versions WHERE owner_id=$1 AND image_id=ANY($2) ORDER BY image_id,created_at LIMIT 501").bind(owner).bind(&ids).fetch_all(&app.db).await?;
    if rows.len() + versions.len() > 500
        || rows.iter().map(|i| i.size).sum::<i64>() + versions.iter().map(|i| i.size).sum::<i64>()
            > 512 * 1024 * 1024
    {
        return Err(Error::bad("An archive can contain up to 500 images and 512 MB. Split larger exports into folders."));
    }
    auth::rate(app, &format!("archive:{owner}"), 6, 60).await?;
    let permit = app.upload.clone().try_acquire_owned().map_err(|_| {
        Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Archive capacity is busy. Retry shortly.".into(),
        )
    })?;
    let mut temp = TempFile::new(app);
    let file = std::fs::File::create(&temp.0)?;
    let mut writer = zip::ZipWriter::new(file);
    let metadata = serde_json::to_vec_pretty(&rows).map_err(Error::internal)?;
    writer
        .start_file("metadata.json", zip::write::SimpleFileOptions::default())
        .map_err(Error::internal)?;
    writer.write_all(&metadata)?;
    writer
        .start_file("versions.json", zip::write::SimpleFileOptions::default())
        .map_err(Error::internal)?;
    writer.write_all(&serde_json::to_vec_pretty(&versions).map_err(Error::internal)?)?;
    let folders: Vec<(Uuid, Option<Uuid>, String)> =
        sqlx::query_as("SELECT id,parent_id,name FROM folders WHERE owner_id=$1")
            .bind(owner)
            .fetch_all(&app.db)
            .await?;
    let folder_map: std::collections::HashMap<_, _> = folders
        .into_iter()
        .map(|(id, parent, name)| (id, (parent, name)))
        .collect();
    let mut files: Vec<(String, String, i64)> = versions
        .into_iter()
        .map(|v| {
            (
                format!("versions/{}/{}.{}", v.image_id, v.id, v.extension),
                v.storage_key,
                v.size,
            )
        })
        .collect();
    for im in rows {
        let mut parents = Vec::new();
        let mut next = im.folder_id;
        let mut visited = std::collections::HashSet::new();
        while let Some(folder) = next {
            if !visited.insert(folder) {
                break;
            }
            if let Some((parent, name)) = folder_map.get(&folder) {
                parents.push(name.replace(':', "_"));
                next = *parent;
            } else {
                break;
            }
        }
        parents.reverse();
        let directory = if parents.is_empty() {
            "root".to_owned()
        } else {
            parents.join("/")
        };
        let name = format!(
            "{}/{}-{}",
            directory,
            im.id,
            crate::uploads::filename(&im.filename).replace(':', "_")
        );
        files.push((name, im.storage_key, im.size));
    }
    for (name, key, size) in files {
        let data = app
            .store
            .get(&object_store::path::Path::from(key))
            .await
            .map_err(Error::internal)?
            .bytes()
            .await
            .map_err(Error::internal)?;
        if data.len() as i64 != size {
            return Err(Error::bad(
                "An image failed its storage size check. Retry after checking storage integrity.",
            ));
        }
        let moved = tokio::task::spawn_blocking(move || -> Result<_> {
            let guard = temp;
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .map_err(Error::internal)?;
            writer.write_all(&data)?;
            Ok((writer, guard))
        })
        .await
        .map_err(Error::internal)??;
        writer = moved.0;
        temp = moved.1;
    }
    let (file, temp) = tokio::task::spawn_blocking(move || -> Result<_> {
        let file = writer.finish().map_err(Error::internal)?;
        Ok((file, temp))
    })
    .await
    .map_err(Error::internal)??;
    let length = file.metadata()?.len();
    drop(file);
    let file = tokio::fs::File::open(&temp.0).await?;
    let stream = futures::stream::try_unfold(
        (file, temp, permit),
        |(mut file, guard, permit)| async move {
            let mut data = vec![0u8; 64 * 1024];
            let n = file.read(&mut data).await?;
            if n == 0 {
                Ok::<_, std::io::Error>(None)
            } else {
                data.truncate(n);
                Ok(Some((bytes::Bytes::from(data), (file, guard, permit))))
            }
        },
    );
    let mut response = (
        [
            (header::CONTENT_TYPE, "application/zip".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"luma-{label}.zip\""),
            ),
            (header::CONTENT_LENGTH, length.to_string()),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        Body::from_stream(stream),
    )
        .into_response();
    response
        .extensions_mut()
        .insert(crate::operations::Metered {
            owner,
            bytes: length as i64,
            archive: true,
        });
    Ok(response)
}
