use crate::{
    error::Result,
    processing::{self, Transform},
    state::App,
};
use object_store::ObjectStoreExt;
use std::time::Duration;
pub async fn run(app: App) -> Result<()> {
    tokio::spawn(crate::integrations::worker(app.clone()));
    let mut ticks = 0u64;
    let worker = uuid::Uuid::new_v4();
    let mut heartbeat = std::time::Instant::now() - Duration::from_secs(30);
    crate::operations::log(&app, "worker", "info", "Image worker started", None).await;
    loop {
        if heartbeat.elapsed() > Duration::from_secs(10) {
            sqlx::query("INSERT INTO worker_heartbeats(id) VALUES($1) ON CONFLICT(id) DO UPDATE SET seen_at=now(),job_id=NULL").bind(worker).execute(&app.db).await?;
            heartbeat = std::time::Instant::now();
        }
        if let Err(error) = crate::lifecycle::deliver_mail(&app).await {
            tracing::warn!(error=%error.0,"Email worker iteration failed");
        }
        if ticks % 30 == 0 {
            crate::integrations::maintenance(&app).await?;
            crate::uploads::cleanup(&app).await?;
            sqlx::query("UPDATE jobs SET status='pending',available_at=now() WHERE status='running' AND locked_at<now()-interval '2 minutes'").execute(&app.db).await?;
            sqlx::query("DELETE FROM album_unlocks WHERE expires_at<now()")
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM share_unlocks WHERE expires_at<now()")
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM sessions WHERE expires_at<now()")
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM account_actions WHERE expires_at<now()")
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM login_history WHERE created_at<now()-interval '90 days'")
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM delivery_events WHERE created_at<now()-$1*interval '1 day'")
                .bind(app.config.analytics.retention_days)
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM events WHERE created_at<now()-$1*interval '1 day'")
                .bind(app.config.analytics.retention_days)
                .execute(&app.db)
                .await?;
            sqlx::query("WITH RECURSIVE retention AS (SELECT id,owner_id,retention_days AS days FROM folders WHERE retention_days IS NOT NULL UNION ALL SELECT f.id,f.owner_id,r.days FROM folders f JOIN retention r ON f.parent_id=r.id AND f.owner_id=r.owner_id) UPDATE images i SET deleted_at=now(),updated_at=now() FROM retention r WHERE i.folder_id=r.id AND i.owner_id=r.owner_id AND i.deleted_at IS NULL AND i.created_at<now()-r.days*interval '1 day'").execute(&app.db).await?;
            // Only authenticated profile uploads with their own elapsed deadline enter trash.
            // Do not infer eligibility from the folder, filename, hash or current profile settings.
            sqlx::query("UPDATE images SET deleted_at=expires_at,updated_at=now() WHERE source='ShareX' AND upload_profile_id IS NOT NULL AND deleted_at IS NULL AND expires_at<=now()")
                .execute(&app.db)
                .await?;
            let policy = crate::identity::Policy::load(&app).await?;
            sqlx::query("DELETE FROM worker_heartbeats WHERE seen_at<now()-interval '24 hours'")
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM operation_logs WHERE created_at<now()-interval '30 days'")
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM audit_events WHERE created_at<now()-interval '365 days'")
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM account_usage WHERE day<current_date-400")
                .execute(&app.db)
                .await?;
            if app.config.analytics.enabled && policy.analytics {
                sqlx::query("INSERT INTO storage_samples(owner_id,day,bytes,images) SELECT u.id,current_date,(SELECT COALESCE(sum(size),0) FROM images WHERE owner_id=u.id)+(SELECT COALESCE(sum(size),0) FROM image_versions WHERE owner_id=u.id)+(SELECT COALESCE(sum(size),0) FROM files WHERE owner_id=u.id),(SELECT count(*) FROM images WHERE owner_id=u.id AND deleted_at IS NULL) FROM users u ON CONFLICT(owner_id,day) DO UPDATE SET bytes=excluded.bytes,images=excluded.images,sampled_at=now()").execute(&app.db).await?;
            }
            sqlx::query("DELETE FROM storage_samples WHERE day<current_date-$1::integer")
                .bind(app.config.analytics.retention_days)
                .execute(&app.db)
                .await?;
            sqlx::query("DELETE FROM images WHERE deleted_at<now()-$1*interval '1 day' OR expires_at<now()-$1*interval '1 day'").bind(policy.trash_days).execute(&app.db).await?;
            trim_cache(&app).await;
            collect_garbage(&app).await?;
        }
        ticks += 1;
        let job:Option<(i64,String,String)>=sqlx::query_as("UPDATE jobs SET status='running',locked_at=now(),attempts=attempts+1 WHERE id=(SELECT id FROM jobs WHERE status='pending' AND available_at<=now() ORDER BY id FOR UPDATE SKIP LOCKED LIMIT 1) RETURNING id,image_id,kind").fetch_optional(&app.db).await?;
        if let Some((id, image_id, kind)) = job {
            sqlx::query("UPDATE worker_heartbeats SET seen_at=now(),job_id=$1 WHERE id=$2")
                .bind(id)
                .bind(worker)
                .execute(&app.db)
                .await?;
            let key: Option<(String, i32)> =
                sqlx::query_as("SELECT storage_key,frames FROM images WHERE id=$1")
                    .bind(&image_id)
                    .fetch_optional(&app.db)
                    .await?;
            let result = if let Some((key, frames)) = key {
                if kind == "metadata" {
                    crate::metadata::backfill(&app, &image_id, &key).await
                } else if kind == "ocr" {
                    crate::metadata::ocr(&app, &image_id, &key).await
                } else {
                    processing::variant(
                        &app,
                        &key,
                        &image_id,
                        &Transform {
                            w: Some(600),
                            format: Some(if frames > 1 { "gif" } else { "webp" }.into()),
                            ..Default::default()
                        },
                    )
                    .await
                    .map(|_| ())
                }
            } else {
                Ok(())
            };
            match result {
                Ok(()) => {
                    sqlx::query("UPDATE jobs SET status='done',error=NULL WHERE id=$1")
                        .bind(id)
                        .execute(&app.db)
                        .await?;
                }
                Err(e) => {
                    crate::operations::log(
                        &app,
                        "processing",
                        "error",
                        &format!("{kind} job failed (status {})", e.0.as_u16()),
                        Some(id),
                    )
                    .await;
                    sqlx::query("UPDATE jobs SET status=CASE WHEN attempts>=3 THEN 'failed' ELSE 'pending' END,error=$1,available_at=now()+interval '30 seconds' WHERE id=$2").bind(e.1).bind(id).execute(&app.db).await?;
                }
            }
        } else {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }
}
async fn trim_cache(app: &App) {
    let mut files = Vec::new();
    let mut total = 0u64;
    if let Ok(mut entries) = tokio::fs::read_dir(app.data.join("cache")).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            if let Ok(m) = entry.metadata().await {
                if m.is_file() {
                    total += m.len();
                    files.push((m.modified().ok(), entry.path(), m.len()));
                }
            }
        }
    }
    files.sort_by_key(|f| f.0);
    for (time, path, size) in files {
        let old = time.is_some_and(|t| {
            t.elapsed().unwrap_or_default()
                > Duration::from_secs(app.config.processing.cache_days * 86400)
        });
        if old || total > app.config.processing.cache_bytes {
            if tokio::fs::remove_file(path).await.is_ok() {
                total = total.saturating_sub(size);
            }
        }
    }
    if let Ok(mut entries) = tokio::fs::read_dir(app.data.join("tmp")).await {
        while let Ok(Some(e)) = entries.next_entry().await {
            if let Ok(m) = e.metadata().await {
                if m.modified()
                    .ok()
                    .is_some_and(|t| t.elapsed().unwrap_or_default() > Duration::from_secs(3600))
                {
                    let _ = tokio::fs::remove_file(e.path()).await;
                }
            }
        }
    }
}

// Only keys explicitly queued by an image DELETE are candidates. Never scan/delete arbitrary bucket objects.
async fn collect_garbage(app: &App) -> Result<()> {
    let candidates: Vec<(String, uuid::Uuid)> = sqlx::query_as(
        "SELECT storage_key,owner_id FROM garbage_objects WHERE eligible_at<now() LIMIT 100",
    )
    .fetch_all(&app.db)
    .await?;
    for (key, owner) in candidates {
        let mut tx = app.db.begin().await?;
        // Uploads take this same per-owner lock before storing an object and committing its reference.
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
            .bind(owner)
            .execute(&mut *tx)
            .await?;
        let used: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM images WHERE storage_key=$1 UNION ALL SELECT 1 FROM image_versions WHERE storage_key=$1 UNION ALL SELECT 1 FROM files WHERE storage_key=$1)")
                .bind(&key)
                .fetch_one(&mut *tx)
                .await?;
        if !used {
            match app
                .store
                .delete(&object_store::path::Path::from(key.clone()))
                .await
            {
                Ok(()) => {}
                Err(object_store::Error::NotFound { .. }) => {}
                Err(e) => {
                    tracing::warn!(error=%e,"Garbage collection will retry");
                    continue;
                }
            }
        }
        sqlx::query("DELETE FROM garbage_objects WHERE storage_key=$1")
            .bind(&key)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    Ok(())
}
