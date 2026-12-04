//! Offline operator tools. All commands hold the exclusive storage lease.
use crate::{
    error::{Error, Result},
    state::App,
};
use futures::TryStreamExt;
use object_store::ObjectStoreExt;
use object_store::{
    aws::AmazonS3Builder, local::LocalFileSystem, path::Path, ObjectStore, PutMode, PutOptions,
};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, sqlx::FromRow, Serialize)]
struct Reference {
    storage_key: String,
    sha256: String,
    size: i64,
}
pub fn key(app: &App, owner: uuid::Uuid, sha: &str, extension: &str) -> String {
    if app.config.storage.deduplication == "none" {
        format!("{owner}/{}/{sha}.{extension}", uuid::Uuid::new_v4())
    } else {
        format!("{owner}/{sha}.{extension}")
    }
}
async fn references(app: &App) -> Result<BTreeMap<String, Reference>> {
    let rows: Vec<Reference> = sqlx::query_as("SELECT storage_key,sha256,size FROM images UNION SELECT storage_key,sha256,size FROM image_versions UNION SELECT storage_key,sha256,size FROM files").fetch_all(&app.db).await?;
    let mut refs = BTreeMap::<String, Reference>::new();
    for row in rows {
        if !(0..=40 * 1024 * 1024).contains(&row.size) {
            return Err(Error::bad(
                "Stored object metadata exceeds the supported object budget.",
            ));
        }
        Path::parse(&row.storage_key).map_err(Error::internal)?;
        if let Some(old) = refs.insert(row.storage_key.clone(), row.clone()) {
            if old.sha256 != row.sha256 || old.size != row.size {
                return Err(Error::bad(
                    "Conflicting database references; repair metadata before moving objects.",
                ));
            }
        }
    }
    Ok(refs)
}
// Bound downloads independently of object metadata supplied by a provider.
async fn read_verified(store: &dyn ObjectStore, row: &Reference, retain: bool) -> Result<Vec<u8>> {
    let object = store.get(&Path::from(row.storage_key.clone())).await?;
    if object.meta.size != row.size as u64 {
        return Err(Error::bad("Object size does not match the database."));
    }
    let mut stream = object.into_stream();
    let mut sha = Sha256::new();
    let mut size = 0u64;
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.try_next().await? {
        size += chunk.len() as u64;
        if size > row.size as u64 {
            return Err(Error::bad("Object exceeded its recorded size."));
        }
        sha.update(&chunk);
        if retain {
            bytes.extend_from_slice(&chunk);
        }
    }
    if size != row.size as u64 || hex::encode(sha.finalize()) != row.sha256 {
        return Err(Error::bad("Object SHA-256 does not match the database."));
    }
    Ok(bytes)
}
fn local(directory: &str) -> Result<Arc<dyn ObjectStore>> {
    let path = std::path::Path::new(directory);
    if !path.is_absolute() {
        return Err(Error::bad("Use an absolute object directory."));
    }
    std::fs::create_dir_all(path)?;
    Ok(Arc::new(
        LocalFileSystem::new_with_prefix(path).map_err(Error::internal)?,
    ))
}
fn target() -> Result<Arc<dyn ObjectStore>> {
    match std::env::var("MIGRATION_PROVIDER").as_deref() {
        Ok("local") => local(
            &std::env::var("MIGRATION_DIRECTORY")
                .map_err(|_| Error::bad("Set MIGRATION_DIRECTORY."))?,
        ),
        Ok("s3") => {
            let mut builder = AmazonS3Builder::new();
            for (key, value) in std::env::vars() {
                if let Some(key) = key.strip_prefix("MIGRATION_") {
                    if key.starts_with("AWS_") {
                        builder = builder.with_config(
                            key.to_ascii_lowercase().parse().map_err(Error::internal)?,
                            value,
                        );
                    }
                }
            }
            Ok(Arc::new(builder.build().map_err(Error::internal)?))
        }
        _ => Err(Error::bad(
            "Set MIGRATION_PROVIDER to local or s3 and supply its MIGRATION_ settings.",
        )),
    }
}
async fn copy(
    source: &dyn ObjectStore,
    destination: &dyn ObjectStore,
    refs: &BTreeMap<String, Reference>,
) -> Result<()> {
    let mut copied = 0;
    let mut existing = 0;
    for row in refs.values() {
        let path = Path::from(row.storage_key.clone());
        let bytes = read_verified(source, row, true).await?;
        match destination.head(&path).await {
            Ok(_) => {
                read_verified(destination, row, false).await?;
                existing += 1;
            }
            Err(object_store::Error::NotFound { .. }) => {
                destination
                    .put_opts(
                        &path,
                        bytes.into(),
                        PutOptions {
                            mode: PutMode::Create,
                            ..Default::default()
                        },
                    )
                    .await?;
                read_verified(destination, row, false).await?;
                copied += 1;
            }
            Err(e) => return Err(e.into()),
        }
    }
    println!(
        "{}",
        json!({"operation":"copy","verified":refs.len(),"copied":copied,"existing":existing,"source_deleted":false})
    );
    Ok(())
}
pub async fn run(app: &App, args: &[String]) -> Result<()> {
    let refs = references(app).await?;
    match args.first().map(String::as_str) {
        Some("check") if args.len() == 1 => {
            let mut failures = 0;
            for row in refs.values() {
                if read_verified(app.store.as_ref(), row, false).await.is_err() {
                    failures += 1;
                    println!("{}", json!({"object":row.storage_key,"status":"missing_or_corrupt"}));
                }
            }
            println!("{}", json!({"operation":"check","objects":refs.len(),"failures":failures}));
            if failures > 0 { return Err(Error::bad("Integrity check failed; no objects were changed.")); }
        },
        Some("orphans") | Some("gc") if args.len() == 1 || (args.len() == 2 && args[0] == "gc" && args[1] == "--apply") => {
            let apply = args.get(1).is_some_and(|v| v == "--apply");
            let cutoff = chrono::Utc::now() - chrono::Duration::hours(48);
            let mut stream = app.store.list(None);
            let mut candidates = 0;
            let mut deleted = 0;
            while let Some(object) = stream.try_next().await? {
                let key = object.location.to_string();
                if refs.contains_key(&key) { continue; }
                let eligible = managed_key(&key) && object.last_modified < cutoff;
                candidates += 1;
                if apply && eligible { app.store.delete(&object.location).await?; deleted += 1; }
                println!("{}", json!({"object":key,"bytes":object.size,"eligible":eligible,"deleted":apply && eligible}));
            }
            println!("{}", json!({"operation":"orphans","unreferenced":candidates,"deleted":deleted,"grace_hours":48}));
        },
        Some("copy") if args.len() == 1 => copy(app.store.as_ref(), target()?.as_ref(), &refs).await?,
        Some("export") if args.len() == 2 => {
            let destination = local(&args[1])?;
            copy(app.store.as_ref(), destination.as_ref(), &refs).await?;
            let manifest = json!({"version":1,"objects":refs.values().collect::<Vec<_>>()});
            // Manifest is outside the object namespace and contains no credentials.
            let manifest_path = std::path::Path::new(&args[1]).join("../manifest.json");
            tokio::fs::write(manifest_path, serde_json::to_vec_pretty(&manifest)?).await?;
        },
        Some("import") if args.len() == 2 => copy(local(&args[1])?.as_ref(), app.store.as_ref(), &refs).await?,
        _ => return Err(Error::bad("Usage: luma-api storage check | orphans | gc [--apply] | copy | export /backup/objects | import /backup/objects"))
    }
    Ok(())
}
fn managed_key(key: &str) -> bool {
    let parts: Vec<_> = key.split('/').collect();
    if !(2..=3).contains(&parts.len()) || uuid::Uuid::parse_str(parts[0]).is_err() {
        return false;
    }
    if parts.len() == 3 && uuid::Uuid::parse_str(parts[1]).is_err() {
        return false;
    }
    let Some((sha, ext)) = parts.last().unwrap().split_once('.') else {
        return false;
    };
    sha.len() == 64
        && sha.bytes().all(|b| b.is_ascii_hexdigit())
        && [
            "png", "jpg", "jpeg", "webp", "gif", "bmp", "tiff", "ico", "bin",
        ]
        .contains(&ext)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gc_only_recognizes_our_namespace() {
        let owner = uuid::Uuid::new_v4();
        let sha = "a".repeat(64);
        assert!(managed_key(&format!("{owner}/{sha}.png")));
        assert!(managed_key(&format!(
            "{owner}/{}/{sha}.gif",
            uuid::Uuid::new_v4()
        )));
        assert!(!managed_key("unrelated/important.txt"));
        assert!(!managed_key(&format!("{owner}/../{sha}.png")));
        assert!(!managed_key(&format!("{owner}/{sha}.txt")));
    }
}
