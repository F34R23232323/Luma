use crate::{
    auth,
    error::{Error, Result},
    identity,
    state::App,
};
use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Datelike, Duration, Months, Timelike, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, QueryBuilder};
use std::{collections::BTreeMap, net::SocketAddr};
use uuid::Uuid;

#[derive(Deserialize, Default)]
pub struct Input {
    pub days: Option<i64>,
    pub bucket: Option<String>,
    pub folder: Option<Uuid>,
    pub image: Option<String>,
    pub owner: Option<Uuid>,
    pub global: Option<bool>,
    pub country: Option<String>,
    pub exclude_bots: Option<bool>,
}
struct Scope {
    owner: Option<Uuid>,
    folder: Option<Uuid>,
    image: Option<String>,
    country: Option<String>,
    exclude_bots: bool,
}
const AGG:&str="jsonb_build_object('requests',count(*) FILTER(WHERE e.kind<>'viewer'),'viewer_visits',count(*) FILTER(WHERE e.kind='viewer'),'unique_viewer_days',count(DISTINCT e.visitor) FILTER(WHERE e.kind='viewer' AND NOT e.bot),'downloads',count(*) FILTER(WHERE e.kind='download' AND e.status=200),'bandwidth',COALESCE(sum(e.bytes),0),'automated_requests',count(*) FILTER(WHERE e.bot AND e.kind<>'viewer'),'thumbnails',count(*) FILTER(WHERE e.kind='thumbnail'),'conditional_requests',count(*) FILTER(WHERE e.status=304),'cache_hits',count(*) FILTER(WHERE e.cache='hit'),'cache_misses',count(*) FILTER(WHERE e.cache='miss'),'transforms',count(*) FILTER(WHERE e.cache IN('hit','miss')),'average_ms',COALESCE(round(avg(e.elapsed_ms)),0))";
fn folder_filter(q: &mut QueryBuilder<Postgres>, folder: Uuid, column: &str) {
    q.push(" AND ").push(column).push(" IN(WITH RECURSIVE descendants AS(SELECT id FROM folders WHERE id=").push_bind(folder).push(" UNION ALL SELECT f.id FROM folders f JOIN descendants d ON f.parent_id=d.id) SELECT id FROM descendants)");
}
fn events(q: &mut QueryBuilder<Postgres>, s: &Scope, start: DateTime<Utc>, end: DateTime<Utc>) {
    q.push(" WHERE e.created_at>=")
        .push_bind(start)
        .push(" AND e.created_at<")
        .push_bind(end);
    if let Some(owner) = s.owner {
        q.push(" AND e.owner_id=").push_bind(owner);
    }
    if let Some(folder) = s.folder {
        folder_filter(q, folder, "e.folder_id");
    }
    if let Some(image) = &s.image {
        q.push(" AND e.image_id=").push_bind(image.clone());
    }
    if let Some(country) = &s.country {
        q.push(" AND COALESCE(e.country,'ZZ')=")
            .push_bind(country.clone());
    }
    if s.exclude_bots {
        q.push(" AND NOT e.bot");
    }
}
fn images(q: &mut QueryBuilder<Postgres>, s: &Scope) {
    q.push(" WHERE true");
    if let Some(owner) = s.owner {
        q.push(" AND i.owner_id=").push_bind(owner);
    }
    if let Some(folder) = s.folder {
        folder_filter(q, folder, "i.folder_id");
    }
    if let Some(image) = &s.image {
        q.push(" AND i.id=").push_bind(image.clone());
    }
}
async fn summary(app: &App, s: &Scope, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Value> {
    let mut q = QueryBuilder::new("SELECT ");
    q.push(AGG).push(" FROM delivery_events e");
    events(&mut q, s, start, end);
    Ok(q.build_query_scalar().fetch_one(&app.db).await?)
}
fn zero() -> Value {
    json!({"requests":0,"viewer_visits":0,"unique_viewer_days":0,"downloads":0,"bandwidth":0,"automated_requests":0,"thumbnails":0,"conditional_requests":0,"cache_hits":0,"cache_misses":0,"transforms":0,"average_ms":0})
}
fn floor(at: DateTime<Utc>, bucket: &str) -> DateTime<Utc> {
    let day = at
        .with_hour(0)
        .unwrap()
        .with_minute(0)
        .unwrap()
        .with_second(0)
        .unwrap()
        .with_nanosecond(0)
        .unwrap();
    match bucket {
        "hour" => at
            .with_minute(0)
            .unwrap()
            .with_second(0)
            .unwrap()
            .with_nanosecond(0)
            .unwrap(),
        "week" => day - Duration::days(day.weekday().num_days_from_monday() as i64),
        "month" => day.with_day(1).unwrap(),
        _ => day,
    }
}
fn next(at: DateTime<Utc>, bucket: &str) -> DateTime<Utc> {
    match bucket {
        "hour" => at + Duration::hours(1),
        "week" => at + Duration::weeks(1),
        "month" => at.checked_add_months(Months::new(1)).unwrap(),
        _ => at + Duration::days(1),
    }
}
pub async fn report(
    State(app): State<App>,
    h: HeaderMap,
    Query(p): Query<Input>,
) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let global = p.global.unwrap_or(false);
    if global || p.owner.is_some_and(|owner| owner != u.id) {
        identity::permission(&app, &u, "admin:analytics").await?;
    } else {
        identity::permission(&app, &u, "library").await?;
    }
    let owner = if global {
        p.owner
    } else {
        Some(p.owner.unwrap_or(u.id))
    };
    let days = p.days.unwrap_or(30);
    let bucket = p.bucket.unwrap_or_else(|| {
        if days == 1 {
            "hour"
        } else if days > 90 {
            "month"
        } else if days > 30 {
            "week"
        } else {
            "day"
        }
        .into()
    });
    if !(1..=365).contains(&days)
        || !["hour", "day", "week", "month"].contains(&bucket.as_str())
        || (bucket == "hour" && days > 7)
        || p.country
            .as_ref()
            .is_some_and(|c| c.len() != 2 || !c.bytes().all(|b| b.is_ascii_uppercase()))
    {
        return Err(Error::bad("Choose 1–365 days, a valid interval and a two-letter country code. Hourly graphs cover at most seven days."));
    }
    if let Some(folder) = p.folder {
        let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM folders WHERE id=$1 AND ($2::uuid IS NULL OR owner_id=$2))").bind(folder).bind(owner).fetch_one(&app.db).await?;
        if !exists {
            return Err(Error::missing());
        }
    }
    if let Some(image) = &p.image {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM images WHERE id=$1 AND ($2::uuid IS NULL OR owner_id=$2))",
        )
        .bind(image)
        .bind(owner)
        .fetch_one(&app.db)
        .await?;
        if !exists {
            return Err(Error::missing());
        }
    }
    let scope = Scope {
        owner,
        folder: p.folder,
        image: p.image,
        country: p.country,
        exclude_bots: p.exclude_bots.unwrap_or(false),
    };
    let end = Utc::now();
    let start = end - Duration::days(days);
    let previous_start = start - Duration::days(days);
    let current = summary(&app, &scope, start, end).await?;
    let previous = summary(&app, &scope, previous_start, start).await?;
    let mut q = QueryBuilder::new("SELECT jsonb_build_object('at',date_trunc(");
    q.push_bind(bucket.clone())
        .push(",e.created_at))||")
        .push(AGG)
        .push(" FROM delivery_events e");
    events(&mut q, &scope, start, end);
    q.push(" GROUP BY date_trunc($1,e.created_at) ORDER BY 1");
    let raw: Vec<Value> = q.build_query_scalar().fetch_all(&app.db).await?;
    let by_time: BTreeMap<_, _> = raw
        .into_iter()
        .filter_map(|v| {
            DateTime::parse_from_rfc3339(v["at"].as_str()?)
                .ok()
                .map(|at| (at.with_timezone(&Utc), v))
        })
        .collect();
    let mut history = Vec::new();
    let mut cursor = floor(start, &bucket);
    while cursor <= end {
        let mut row = by_time.get(&cursor).cloned().unwrap_or_else(zero);
        row["at"] = json!(cursor);
        history.push(row);
        cursor = next(cursor, &bucket);
    }
    let mut distributions = serde_json::Map::new();
    for (name, column) in [
        ("referrers", "NULLIF(e.referrer,'')"),
        ("browsers", "e.browser"),
        ("systems", "e.os"),
        ("devices", "e.device"),
        ("countries", "e.country"),
        ("output_formats", "NULLIF(e.format,'')"),
        ("cache", "e.cache"),
    ] {
        let fallback = if name == "countries" {
            "ZZ"
        } else {
            "Direct or unknown"
        };
        let mut q = QueryBuilder::new("SELECT jsonb_build_object('name',COALESCE(");
        q.push(column).push(",").push_bind(fallback).push(
            "),'count',count(*),'bandwidth',COALESCE(sum(e.bytes),0)) FROM delivery_events e",
        );
        events(&mut q, &scope, start, end);
        q.push(" AND e.kind<>'viewer' GROUP BY ")
            .push(column)
            .push(if name == "countries" {
                " ORDER BY count(*) DESC LIMIT 300"
            } else {
                " ORDER BY count(*) DESC LIMIT 30"
            });
        let rows: Vec<Value> = q.build_query_scalar().fetch_all(&app.db).await?;
        distributions.insert(name.into(), json!(rows));
    }
    let mut q=QueryBuilder::new("SELECT jsonb_build_object('id',e.image_id,'title',COALESCE(max(i.title),'Removed image'),'extension',max(i.extension),'requests',count(*) FILTER(WHERE e.kind<>'viewer'),'visits',count(*) FILTER(WHERE e.kind='viewer'),'bandwidth',sum(e.bytes),'owner_id',e.owner_id) FROM delivery_events e LEFT JOIN images i ON i.id=e.image_id");
    events(&mut q, &scope, start, end);
    q.push(" GROUP BY e.image_id,e.owner_id ORDER BY count(*) DESC LIMIT 10");
    let popular: Vec<Value> = q.build_query_scalar().fetch_all(&app.db).await?;
    let mut q=QueryBuilder::new("SELECT jsonb_build_object('id',e.folder_id,'name',COALESCE(max(f.name),'Unfiled or removed'),'requests',count(*) FILTER(WHERE e.kind<>'viewer'),'bandwidth',sum(e.bytes)) FROM delivery_events e LEFT JOIN folders f ON f.id=e.folder_id");
    events(&mut q, &scope, start, end);
    q.push(" GROUP BY e.folder_id ORDER BY count(*) DESC LIMIT 10");
    let active_folders: Vec<Value> = q.build_query_scalar().fetch_all(&app.db).await?;
    let mut q=QueryBuilder::new("SELECT jsonb_build_object('images',count(*) FILTER(WHERE i.deleted_at IS NULL),'all_time_requests',COALESCE(sum(i.views),0),'all_time_downloads',COALESCE(sum(i.downloads),0),'trash',count(*) FILTER(WHERE i.deleted_at IS NOT NULL),'storage',COALESCE(sum(i.size+(SELECT COALESCE(sum(v.size),0) FROM image_versions v WHERE v.image_id=i.id)),0),'today',count(*) FILTER(WHERE i.created_at>=current_date),'week',count(*) FILTER(WHERE i.created_at>=now()-interval '7 days'),'month',count(*) FILTER(WHERE i.created_at>=now()-interval '30 days')) FROM images i");
    images(&mut q, &scope);
    let mut inventory: Value = q.build_query_scalar().fetch_one(&app.db).await?;
    let totals:Value=sqlx::query_scalar("SELECT jsonb_build_object('quota',(SELECT COALESCE(sum(quota),0) FROM users WHERE $1::uuid IS NULL OR id=$1),'folders',(SELECT count(*) FROM folders WHERE $1::uuid IS NULL OR owner_id=$1),'collections',(SELECT count(*) FROM collections WHERE $1::uuid IS NULL OR owner_id=$1))").bind(owner).fetch_one(&app.db).await?;
    if let (Some(a), Some(b)) = (inventory.as_object_mut(), totals.as_object()) {
        a.extend(b.clone());
    }
    let mut formats=QueryBuilder::new("SELECT jsonb_build_object('name',upper(i.extension),'count',count(*),'size',sum(i.size)) FROM images i");
    images(&mut formats, &scope);
    formats.push(" AND i.deleted_at IS NULL GROUP BY i.extension ORDER BY sum(i.size) DESC");
    let formats: Vec<Value> = formats.build_query_scalar().fetch_all(&app.db).await?;
    let mut folders=QueryBuilder::new("SELECT jsonb_build_object('id',i.folder_id,'name',COALESCE(max(f.name),'Unfiled'),'count',count(*),'size',sum(i.size)) FROM images i LEFT JOIN folders f ON f.id=i.folder_id");
    images(&mut folders, &scope);
    folders
        .push(" AND i.deleted_at IS NULL GROUP BY i.folder_id ORDER BY sum(i.size) DESC LIMIT 20");
    let folder_storage: Vec<Value> = folders.build_query_scalar().fetch_all(&app.db).await?;
    let mut sources = QueryBuilder::new(
        "SELECT jsonb_build_object('name',i.source,'count',count(*)) FROM images i",
    );
    images(&mut sources, &scope);
    sources.push(" AND i.deleted_at IS NULL GROUP BY i.source ORDER BY count(*) DESC");
    let sources: Vec<Value> = sources.build_query_scalar().fetch_all(&app.db).await?;
    let mut recent=QueryBuilder::new("SELECT jsonb_build_object('id',i.id,'title',i.title,'extension',i.extension,'owner_id',i.owner_id,'created_at',i.created_at) FROM images i");
    images(&mut recent, &scope);
    recent.push(" AND i.deleted_at IS NULL ORDER BY i.created_at DESC LIMIT 8");
    let recent: Vec<Value> = recent.build_query_scalar().fetch_all(&app.db).await?;
    let mut shares=QueryBuilder::new("SELECT jsonb_build_object('id',s.id,'image_id',i.id,'title',i.title,'extension',i.extension,'alias',s.alias,'created_at',s.created_at,'revoked',s.revoked_at IS NOT NULL,'owner_id',i.owner_id) FROM shares s JOIN images i ON i.id=s.image_id");
    images(&mut shares, &scope);
    shares.push(" ORDER BY s.created_at DESC LIMIT 8");
    let shares: Vec<Value> = shares.build_query_scalar().fetch_all(&app.db).await?;
    let activity:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('kind',kind,'detail',detail,'image_id',image_id,'created_at',created_at) FROM events WHERE ($1::uuid IS NULL OR owner_id=$1) AND kind NOT IN('request','download') ORDER BY created_at DESC LIMIT 20").bind(owner).fetch_all(&app.db).await?;
    let mut uploads = QueryBuilder::new("SELECT jsonb_build_object('at',date_trunc(");
    uploads.push_bind(bucket.clone()).push(",e.created_at),'uploads',count(*),'bytes',COALESCE(sum(e.bytes),0)) FROM events e LEFT JOIN images i ON i.id=e.image_id WHERE e.kind='upload' AND e.created_at>=").push_bind(start).push(" AND e.created_at<").push_bind(end);
    if let Some(owner) = owner {
        uploads.push(" AND e.owner_id=").push_bind(owner);
    }
    if let Some(folder) = scope.folder {
        folder_filter(&mut uploads, folder, "i.folder_id");
    }
    if let Some(image) = &scope.image {
        uploads.push(" AND e.image_id=").push_bind(image.clone());
    }
    uploads.push(" GROUP BY date_trunc($1,e.created_at) ORDER BY 1");
    let uploads: Vec<Value> = uploads.build_query_scalar().fetch_all(&app.db).await?;
    let storage_history: Vec<Value> = if scope.folder.is_none() && scope.image.is_none() {
        sqlx::query_scalar("SELECT jsonb_build_object('date',day,'bytes',sum(bytes),'images',sum(images),'sampled_at',max(sampled_at)) FROM storage_samples WHERE ($1::uuid IS NULL OR owner_id=$1) AND day>=$2::date GROUP BY day ORDER BY day").bind(owner).bind(start.date_naive()).fetch_all(&app.db).await?
    } else {
        vec![]
    };
    let mut downloads=QueryBuilder::new("SELECT jsonb_build_object('image_id',e.image_id,'title',COALESCE(i.title,'Removed image'),'bytes',e.bytes,'created_at',e.created_at) FROM delivery_events e LEFT JOIN images i ON i.id=e.image_id");
    events(&mut downloads, &scope, start, end);
    downloads.push(" AND e.kind='download' AND e.status=200 ORDER BY e.created_at DESC LIMIT 20");
    let downloads: Vec<Value> = downloads.build_query_scalar().fetch_all(&app.db).await?;
    let mut viewed=QueryBuilder::new("SELECT jsonb_build_object('id',e.image_id,'title',COALESCE(max(i.title),'Removed image'),'extension',max(i.extension),'requests',count(*) FILTER(WHERE e.kind<>'viewer'),'visits',count(*) FILTER(WHERE e.kind='viewer'),'bandwidth',sum(e.bytes),'owner_id',e.owner_id) FROM delivery_events e LEFT JOIN images i ON i.id=e.image_id");
    events(&mut viewed, &scope, start, end);
    viewed.push(" GROUP BY e.image_id,e.owner_id HAVING count(*) FILTER(WHERE e.kind='viewer')>0 ORDER BY count(*) FILTER(WHERE e.kind='viewer') DESC LIMIT 10");
    let most_viewed: Vec<Value> = viewed.build_query_scalar().fetch_all(&app.db).await?;
    let since: Option<DateTime<Utc>> = sqlx::query_scalar(
        "SELECT min(created_at) FROM delivery_events WHERE $1::uuid IS NULL OR owner_id=$1",
    )
    .bind(owner)
    .fetch_one(&app.db)
    .await?;
    Ok(Json(
        json!({"current":current,"previous":previous,"storage_history":storage_history,"downloads":downloads,"most_viewed":most_viewed,"history":history,"uploads":uploads,"inventory":inventory,"formats":formats,"folder_storage":folder_storage,"sources":sources,"recent":recent,"shares":shares,"popular":popular,"active_folders":active_folders,"activity":activity,"distributions":distributions,"collection":app.analytics.status(),"first_recorded_at":since,"period":{"start":start,"end":end,"previous_start":previous_start,"days":days,"bucket":bucket},"scope":{"owner":owner,"folder":scope.folder,"image":scope.image,"country":scope.country,"global":global,"exclude_bots":scope.exclude_bots},"can_global":u.permissions.iter().any(|p|p=="*"||p=="admin:analytics")}),
    ))
}
pub async fn visit(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(t): Query<crate::processing::Transform>,
) -> Result<Response> {
    auth::csrf(&app, &h)?;
    let image =
        crate::media::authorize(&app, &h, &id, t.share.as_deref(), t.album.as_deref()).await?;
    auth::rate(&app, &format!("visit:{id}:{}", peer.ip()), 60, 60).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .extensions_mut()
        .insert(crate::analytics::Delivery {
            owner: image.owner_id,
            image: id,
            folder: image.folder_id,
            kind: "viewer",
            bytes: 0,
            format: String::new(),
            cache: "none",
        });
    Ok(response)
}
