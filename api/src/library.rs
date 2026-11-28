use crate::{
    auth,
    error::{Error, Result},
    media::{Image, Listing},
    state::App,
};
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

pub fn query(
    q: &Listing,
    owner: Uuid,
    select: &str,
    similar: Option<i64>,
) -> QueryBuilder<Postgres> {
    let mut sql = QueryBuilder::new(select.to_owned());
    sql.push(" FROM images i WHERE i.owner_id=")
        .push_bind(owner)
        .push(" AND (i.deleted_at IS NOT NULL)=")
        .push_bind(q.trash);
    apply_filters(&mut sql, q, similar);
    sql
}
pub fn apply_filters(sql: &mut QueryBuilder<Postgres>, q: &Listing, similar: Option<i64>) {
    if let Some(id) = q.folder {
        sql.push(" AND i.folder_id=").push_bind(id);
    }
    if q.unfiled {
        sql.push(" AND i.folder_id IS NULL");
    }
    if let Some(id) = q.collection {
        sql.push(" AND EXISTS(SELECT 1 FROM collection_images ci WHERE ci.image_id=i.id AND ci.collection_id=").push_bind(id).push(")");
    }
    if q.favorite {
        sql.push(" AND i.favorite");
    }
    if q.pinned {
        sql.push(" AND i.pinned");
    }
    if !q.q.is_empty() {
        let term = format!("%{}%", q.q.chars().take(200).collect::<String>());
        sql.push(" AND (i.title ILIKE ")
            .push_bind(term.clone())
            .push(" OR i.filename ILIKE ")
            .push_bind(term.clone())
            .push(" OR i.original_filename ILIKE ")
            .push_bind(term.clone())
            .push(" OR i.description ILIKE ")
            .push_bind(term.clone())
            .push(" OR array_to_string(i.tags,' ') ILIKE ")
            .push_bind(term.clone())
            .push(" OR i.ocr_text ILIKE ")
            .push_bind(term)
            .push(")");
    }
    for (column, value) in [
        ("i.extension", &q.format),
        ("i.visibility", &q.visibility),
        ("i.source", &q.source),
    ] {
        if !value.is_empty() {
            sql.push(" AND ")
                .push(column)
                .push("=")
                .push_bind(value.clone());
        }
    }
    if !q.tag.is_empty() {
        sql.push(" AND EXISTS(SELECT 1 FROM unnest(i.tags) tag WHERE lower(tag)=lower(")
            .push_bind(q.tag.clone())
            .push(") OR starts_with(lower(tag),lower(")
            .push_bind(q.tag.clone())
            .push(")||'/'))");
    }
    for (column, value, op) in [
        ("i.size", q.min_size, ">="),
        ("i.size", q.max_size, "<="),
        ("i.width", q.min_width.map(i64::from), ">="),
        ("i.width", q.max_width.map(i64::from), "<="),
        ("i.height", q.min_height.map(i64::from), ">="),
        ("i.height", q.max_height.map(i64::from), "<="),
        ("i.rating", q.rating.map(i64::from), ">="),
    ] {
        if let Some(n) = value {
            sql.push(" AND ").push(column).push(op).push_bind(n);
        }
    }
    if let Some(days) = q.recent_days {
        sql.push(" AND i.created_at>=now()-")
            .push_bind(days)
            .push("*interval '1 day'");
    }
    if !q.after.is_empty() {
        sql.push(" AND i.created_at>=")
            .push_bind(format!("{}T00:00:00Z", q.after))
            .push("::timestamptz");
    }
    if !q.before.is_empty() {
        sql.push(" AND i.created_at<(")
            .push_bind(format!("{}T00:00:00Z", q.before))
            .push("::timestamptz+interval '1 day')");
    }
    if let Ok(color) = i32::from_str_radix(q.color.trim_start_matches('#'), 16) {
        sql.push(" AND EXISTS(SELECT 1 FROM unnest(i.palette) color WHERE (((color>>16)&255)-")
            .push_bind((color >> 16) & 255)
            .push(")^2+(((color>>8)&255)-")
            .push_bind((color >> 8) & 255)
            .push(")^2+((color&255)-")
            .push_bind(color & 255)
            .push(")^2<=")
            .push_bind(64i32.pow(2))
            .push(")");
    }
    if q.duplicates {
        sql.push(" AND EXISTS(SELECT 1 FROM images d WHERE d.owner_id=i.owner_id AND d.sha256=i.sha256 AND d.id<>i.id AND d.deleted_at IS NULL)");
    }
    if let Some(hash) = similar {
        sql.push(" AND i.perceptual_hash IS NOT NULL AND bit_count((i.perceptual_hash # ")
            .push_bind(hash)
            .push(")::bit(64))<=")
            .push_bind(q.distance.unwrap_or(8).clamp(0, 32));
    }
}

pub fn validate(q: &Listing) -> Result<()> {
    if q.q.len() > 200
        || q.tag.len() > 40
        || q.source.len() > 40
        || q.format.len() > 16
        || q.visibility.len() > 16
        || q.sort.len() > 32
        || q.similar.as_ref().is_some_and(|v| v.len() > 64)
        || q.after.len() > 10
        || q.before.len() > 10
        || q.color.len() > 7
    {
        return Err(Error::bad("Search values exceed their supported length."));
    }
    for value in [&q.after, &q.before] {
        if !value.is_empty() && chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").is_err() {
            return Err(Error::bad("Use dates in YYYY-MM-DD format."));
        }
    }
    if q.recent_days.is_some_and(|v| !(1..=3650).contains(&v))
        || q.min_size.is_some_and(|v| v < 0)
        || q.max_size.is_some_and(|v| v < 0)
        || q.rating.is_some_and(|v| !(0..=5).contains(&v))
        || [q.min_width, q.max_width, q.min_height, q.max_height]
            .iter()
            .any(|v| v.is_some_and(|n| !(1..=16384).contains(&n)))
        || (!q.color.is_empty()
            && (q.color.trim_start_matches('#').len() != 6
                || i32::from_str_radix(q.color.trim_start_matches('#'), 16).is_err()))
    {
        return Err(Error::bad(
            "Invalid size, rating, dimensions or color filter.",
        ));
    }
    Ok(())
}
pub async fn list(app: &App, owner: Uuid, mut q: Listing) -> Result<Json<Value>> {
    validate(&q)?;
    let smart = crate::spaces::smart_rules(app, owner, q.collection).await?;
    if smart.is_some() {
        q.collection = None;
    }
    let similar = if let Some(id) = &q.similar {
        media_hash(app, owner, id).await?
    } else {
        None
    };
    let limit = if q.limit == 0 {
        60
    } else {
        q.limit.clamp(1, 100)
    };
    let page = q.page.clamp(0, 100000);
    let order = match q.sort.as_str() {
        "oldest" => "i.created_at ASC",
        "name" => "i.filename ASC",
        "title" => "i.title ASC",
        "size" => "i.size DESC",
        "views" => "i.views DESC",
        "downloads" => "i.downloads DESC",
        "dimensions" => "i.width::bigint*i.height DESC",
        "width" => "i.width DESC",
        "height" => "i.height DESC",
        "format" => "i.extension ASC",
        "rating" => "i.rating DESC",
        "modified" => "i.updated_at DESC",
        _ => "i.created_at DESC",
    };
    let mut sql = query(&q, owner, "SELECT i.*", similar);
    if let Some(rules) = &smart {
        apply_filters(&mut sql, rules, None);
    }
    sql.push(" ORDER BY i.pinned DESC,")
        .push(order)
        .push(",i.id LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(page * limit);
    let images = sql.build_query_as::<Image>().fetch_all(&app.db).await?;
    let mut count = query(&q, owner, "SELECT count(*)", similar);
    if let Some(rules) = &smart {
        apply_filters(&mut count, rules, None);
    }
    let total: i64 = count.build_query_scalar().fetch_one(&app.db).await?;
    Ok(Json(
        json!({"images":images,"total":total,"page":page,"limit":limit}),
    ))
}
async fn media_hash(app: &App, owner: Uuid, id: &str) -> Result<Option<i64>> {
    let image = crate::media::own(app, owner, id).await?;
    if image.perceptual_hash.is_none() {
        return Err(Error::bad("This image has no perceptual hash. Enable perceptual indexing and wait for its metadata job."));
    }
    Ok(image.perceptual_hash)
}
#[derive(Deserialize)]
pub struct Saved {
    pub name: String,
    pub query: Listing,
    pub layout: String,
}
pub async fn searches(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(s)-'owner_id' FROM saved_searches s WHERE owner_id=$1 ORDER BY name",
    )
    .bind(u.id)
    .fetch_all(&app.db)
    .await?;
    Ok(Json(json!(rows)))
}
pub async fn save_search(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Saved>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    validate(&p.query)?;
    if p.name.trim().is_empty()
        || p.name.len() > 80
        || !["masonry", "grid", "list", "compact", "large"].contains(&p.layout.as_str())
    {
        return Err(Error::bad(
            "Use a search name of 1–80 characters and a supported layout.",
        ));
    }
    crate::media::folder_owned(&app, u.id, p.query.folder).await?;
    crate::media::collection_owned(&app, u.id, p.query.collection).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM saved_searches WHERE owner_id=$1")
        .bind(u.id)
        .fetch_one(&app.db)
        .await?;
    if count >= 100 {
        return Err(Error::bad("Save up to 100 searches."));
    }
    let id:Uuid=sqlx::query_scalar("INSERT INTO saved_searches(id,owner_id,name,query,layout) VALUES($1,$2,$3,$4,$5) ON CONFLICT(owner_id,name) DO UPDATE SET query=excluded.query,layout=excluded.layout RETURNING id").bind(Uuid::new_v4()).bind(u.id).bind(p.name.trim()).bind(json!(p.query)).bind(p.layout).fetch_one(&app.db).await?;
    Ok(Json(json!({"id":id})))
}
pub async fn remove_search(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    sqlx::query("DELETE FROM saved_searches WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(u.id)
        .execute(&app.db)
        .await?;
    Ok(Json(json!({"success":true})))
}
pub async fn tags(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("WITH paths AS (SELECT id,unnest(tags) AS name FROM images WHERE owner_id=$1 AND deleted_at IS NULL UNION ALL SELECT NULL::text,name FROM tags WHERE owner_id=$1), expanded AS (SELECT id,array_to_string((string_to_array(name,'/'))[1:depth],'/') AS name FROM paths CROSS JOIN LATERAL generate_series(1,array_length(string_to_array(name,'/'),1)) depth), counts AS (SELECT name,count(DISTINCT id) AS count FROM expanded GROUP BY name) SELECT jsonb_build_object('name',c.name,'color',COALESCE(t.color,'#b7a1ff'),'count',c.count) FROM counts c LEFT JOIN tags t ON t.owner_id=$1 AND t.name=c.name ORDER BY c.name").bind(u.id).fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
#[derive(Deserialize)]
pub struct Tag {
    pub name: String,
    pub color: String,
    pub previous: Option<String>,
}
pub async fn save_tag(
    State(app): State<App>,
    h: HeaderMap,
    Json(mut p): Json<Tag>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    p.name = p.name.trim().to_owned();
    if p.name.trim().is_empty()
        || p.name.len() > 40
        || p.name
            .split('/')
            .any(|v| v.is_empty() || v == "." || v == "..")
        || p.name.chars().any(char::is_control)
        || p.color.len() != 7
        || !p.color.starts_with('#')
        || !p.color[1..].chars().all(|v| v.is_ascii_hexdigit())
    {
        return Err(Error::bad(
            "Use a tag of 1–40 characters and a hexadecimal color. Separate nested tags with /.",
        ));
    }
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,19))")
        .bind(u.id.to_string())
        .execute(&mut *tx)
        .await?;
    if let Some(old) = &p.previous {
        if old != &p.name {
            if old.is_empty() || old.len() > 40 || p.name.starts_with(&format!("{old}/")) {
                return Err(Error::bad(
                    "A tag cannot be moved into its own descendants.",
                ));
            }
            let too_long:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM (SELECT unnest(tags) name FROM images WHERE owner_id=$1 UNION SELECT name FROM tags WHERE owner_id=$1) names WHERE (name=$2 OR starts_with(name,$2||'/')) AND octet_length($3||substring(name FROM char_length($2)+1))>40)").bind(u.id).bind(old).bind(&p.name).fetch_one(&mut *tx).await?;
            if too_long {
                return Err(Error::bad(
                    "A renamed descendant would exceed the 40-character tag limit.",
                ));
            }
            sqlx::query("UPDATE images SET tags=ARRAY(SELECT DISTINCT CASE WHEN tag=$1 OR starts_with(tag,$1||'/') THEN $2||substring(tag FROM char_length($1)+1) ELSE tag END FROM unnest(tags) tag),updated_at=now() WHERE owner_id=$3 AND EXISTS(SELECT 1 FROM unnest(tags) tag WHERE tag=$1 OR starts_with(tag,$1||'/'))").bind(old).bind(&p.name).bind(u.id).execute(&mut *tx).await?;
            sqlx::query("INSERT INTO tags(owner_id,name,color) SELECT owner_id,$3||substring(name FROM char_length($2)+1),color FROM tags WHERE owner_id=$1 AND (name=$2 OR starts_with(name,$2||'/')) ON CONFLICT(owner_id,name) DO NOTHING").bind(u.id).bind(old).bind(&p.name).execute(&mut *tx).await?;
            sqlx::query(
                "DELETE FROM tags WHERE owner_id=$1 AND (name=$2 OR starts_with(name,$2||'/'))",
            )
            .bind(u.id)
            .bind(old)
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query("INSERT INTO tags(owner_id,name,color) VALUES($1,$2,$3) ON CONFLICT(owner_id,name) DO UPDATE SET color=excluded.color").bind(u.id).bind(p.name.trim()).bind(p.color).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
#[derive(Deserialize)]
pub struct RemoveTag {
    pub name: String,
}
pub async fn remove_tag(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<RemoveTag>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    if p.name.is_empty() || p.name.len() > 40 {
        return Err(Error::bad("Choose a valid tag."));
    }
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,19))")
        .bind(u.id.to_string())
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE images SET tags=ARRAY(SELECT tag FROM unnest(tags) tag WHERE tag<>$1 AND NOT starts_with(tag,$1||'/')),updated_at=now() WHERE owner_id=$2 AND EXISTS(SELECT 1 FROM unnest(tags) tag WHERE tag=$1 OR starts_with(tag,$1||'/'))")
        .bind(&p.name)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM tags WHERE owner_id=$1 AND (name=$2 OR starts_with(name,$2||'/'))")
        .bind(u.id)
        .bind(p.name)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}
