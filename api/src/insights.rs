use crate::{
    auth,
    error::{Error, Result},
    state::App,
};
use axum::{extract::State, http::HeaderMap, Json};
use serde_json::{json, Value};
pub async fn stats(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    let summary:Value=sqlx::query_scalar("SELECT jsonb_build_object('images',count(*) FILTER(WHERE deleted_at IS NULL),'storage',COALESCE(sum(size),0)+(SELECT COALESCE(sum(size),0) FROM image_versions WHERE owner_id=$1)+(SELECT COALESCE(sum(size),0) FROM files WHERE owner_id=$1),'favorites',count(*) FILTER(WHERE favorite AND deleted_at IS NULL),'trash',count(*) FILTER(WHERE deleted_at IS NOT NULL),'requests',COALESCE(sum(views),0),'downloads',COALESCE(sum(downloads),0),'today',count(*) FILTER(WHERE created_at>=current_date),'week',count(*) FILTER(WHERE created_at>=now()-interval '7 days'),'month',count(*) FILTER(WHERE created_at>=now()-interval '30 days')) FROM images WHERE owner_id=$1").bind(u.id).fetch_one(&app.db).await?;
    let history:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('date',d::date,'uploads',(SELECT count(*) FROM events WHERE owner_id=$1 AND kind='upload' AND created_at>=d AND created_at<d+interval '1 day'),'requests',(SELECT count(*) FROM events WHERE owner_id=$1 AND kind IN('request','download') AND created_at>=d AND created_at<d+interval '1 day'),'bandwidth',(SELECT COALESCE(sum(bytes),0) FROM events WHERE owner_id=$1 AND kind IN('request','download') AND created_at>=d AND created_at<d+interval '1 day')) FROM generate_series(current_date-29,current_date,interval '1 day') d").bind(u.id).fetch_all(&app.db).await?;
    let formats:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('format',extension,'count',count(*),'size',sum(size)) FROM images WHERE owner_id=$1 AND deleted_at IS NULL GROUP BY extension ORDER BY sum(size) DESC").bind(u.id).fetch_all(&app.db).await?;
    let sources:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('source',source,'count',count(*)) FROM images WHERE owner_id=$1 AND deleted_at IS NULL GROUP BY source").bind(u.id).fetch_all(&app.db).await?;
    let activity:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'kind',kind,'detail',detail,'image_id',image_id,'created_at',created_at) FROM events WHERE owner_id=$1 AND kind NOT IN('request','download') ORDER BY created_at DESC LIMIT 20").bind(u.id).fetch_all(&app.db).await?;
    let bandwidth:i64=sqlx::query_scalar("SELECT COALESCE(sum(bytes),0)::bigint FROM events WHERE owner_id=$1 AND kind IN('request','download')").bind(u.id).fetch_one(&app.db).await?;
    Ok(Json(
        json!({"summary":summary,"quota":u.quota,"history":history,"formats":formats,"sources":sources,"activity":activity,"bandwidth":bandwidth}),
    ))
}
pub async fn health(State(app): State<App>) -> Result<Json<Value>> {
    sqlx::query("SELECT 1").execute(&app.db).await?;
    let pong: String = redis::cmd("PING")
        .query_async(&mut app.redis.clone())
        .await
        .map_err(Error::internal)?;
    Ok(Json(
        json!({"status":"healthy","database":true,"redis":pong=="PONG"}),
    ))
}
pub async fn admin(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    if !u
        .permissions
        .iter()
        .any(|p| p == "*" || p.starts_with("admin:") || p == "moderate")
    {
        return Err(Error::missing());
    }
    let can_users = u.permissions.iter().any(|p| p == "*" || p == "admin:users");
    let can_jobs = u.permissions.iter().any(|p| p == "*" || p == "admin:jobs");
    let users: Vec<Value> = if can_users {
        sqlx::query_scalar("SELECT jsonb_build_object('id',u.id,'name',u.name,'email',u.email,'role',u.role,'disabled',u.disabled,'approved',u.approved,'email_verified',u.email_verified,'quota',u.quota,'bandwidth_limit',u.bandwidth_limit,'daily_upload_limit',u.daily_upload_limit,'created_at',u.created_at,'images',(SELECT count(*) FROM images WHERE owner_id=u.id),'storage',(SELECT COALESCE(sum(size),0) FROM images WHERE owner_id=u.id)+(SELECT COALESCE(sum(size),0) FROM image_versions WHERE owner_id=u.id)+(SELECT COALESCE(sum(size),0) FROM files WHERE owner_id=u.id)) FROM users u ORDER BY created_at").fetch_all(&app.db).await?
    } else {
        vec![]
    };
    let jobs: Vec<Value> = if can_jobs {
        sqlx::query_scalar(
            "SELECT jsonb_build_object('status',status,'count',count(*)) FROM jobs GROUP BY status",
        )
        .fetch_all(&app.db)
        .await?
    } else {
        vec![]
    };
    let failed: Vec<Value> = if can_jobs {
        sqlx::query_scalar("SELECT jsonb_build_object('id',id,'image_id',image_id,'kind',kind,'attempts',attempts,'error',error) FROM jobs WHERE status='failed' ORDER BY id DESC LIMIT 20").fetch_all(&app.db).await?
    } else {
        vec![]
    };
    Ok(Json(
        json!({"users":users,"jobs":jobs,"failed":failed,"can_manage_users":can_users,"can_manage_jobs":can_jobs,"version":env!("CARGO_PKG_VERSION")}),
    ))
}
pub async fn retry_jobs(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    crate::identity::permission(&app, &u, "admin:jobs").await?;
    let r=sqlx::query("UPDATE jobs SET status='pending',attempts=0,available_at=now(),error=NULL WHERE status='failed'").execute(&app.db).await?;
    app.event(u.id, None, "admin", "Retried failed image jobs", 0)
        .await;
    Ok(Json(json!({"count":r.rows_affected()})))
}
