use crate::error::{Error, Result};
use object_store::{aws::AmazonS3Builder, local::LocalFileSystem, ObjectStore};
use sqlx::PgPool;
use std::{path::PathBuf, sync::Arc};
use tokio::sync::Semaphore;
#[derive(Clone)]
pub struct App {
    pub config: crate::config::Config,
    pub db: PgPool,
    pub redis: redis::aio::ConnectionManager,
    pub store: Arc<dyn ObjectStore>,
    pub data: PathBuf,
    pub public_url: String,
    pub secure: bool,
    pub process: Arc<Semaphore>,
    pub upload: Arc<Semaphore>,
    pub setup_hash: String,
    pub auth_key: [u8; 32],
    pub analytics: Arc<crate::analytics::Analytics>,
    // Closing this dedicated connection releases the deployment-wide storage lease.
    pub _storage_lease: Arc<tokio::sync::Mutex<sqlx::PgConnection>>,
}
pub fn hash(v: impl AsRef<[u8]>) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(v.as_ref()))
}
pub fn token() -> String {
    use rand::RngCore;
    let mut b = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}
impl App {
    pub async fn init(maintenance: bool) -> Result<Self> {
        let config = crate::config::Config::load()?;
        let data = PathBuf::from(std::env::var("DATA_DIR").unwrap_or("/data".into()));
        tokio::fs::create_dir_all(data.join("objects")).await?;
        tokio::fs::create_dir_all(data.join("cache")).await?;
        tokio::fs::create_dir_all(data.join("tmp")).await?;
        use sqlx::Connection;
        let database_url = std::env::var("DATABASE_URL").map_err(Error::internal)?;
        let mut storage_lease = sqlx::PgConnection::connect(&database_url).await?;
        let acquired: bool = sqlx::query_scalar(if maintenance {
            "SELECT pg_try_advisory_lock(1280658753,1)"
        } else {
            "SELECT pg_try_advisory_lock_shared(1280658753,1)"
        })
        .fetch_one(&mut storage_lease)
        .await?;
        if !acquired {
            return Err(Error::bad("Storage maintenance requires all API and worker processes to be stopped; services cannot start during maintenance."));
        }
        let db = sqlx::postgres::PgPoolOptions::new()
            .max_connections(12)
            .connect(&std::env::var("DATABASE_URL").map_err(Error::internal)?)
            .await?;
        sqlx::migrate!().run(&db).await.map_err(Error::internal)?;
        let redis =
            redis::Client::open(std::env::var("REDIS_URL").unwrap_or("redis://redis:6379".into()))
                .map_err(Error::internal)?
                .get_connection_manager()
                .await
                .map_err(Error::internal)?;
        let store: Arc<dyn ObjectStore> = if config.storage.provider == "s3" {
            Arc::new(
                AmazonS3Builder::from_env()
                    .build()
                    .map_err(Error::internal)?,
            )
        } else {
            Arc::new(
                LocalFileSystem::new_with_prefix(data.join("objects")).map_err(Error::internal)?,
            )
        };
        let public_url = config
            .app
            .public_url
            .clone()
            .trim_end_matches('/')
            .to_string();
        let parsed = url::Url::parse(&public_url).map_err(Error::internal)?;
        if !["https", "http"].contains(&parsed.scheme())
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err(Error::bad("Invalid PUBLIC_URL"));
        }
        let key = match std::env::var("SETUP_TOKEN") {
            Ok(v) if v.len() >= 32 => v,
            _ => {
                let path = data.join("setup-key");
                match tokio::fs::read_to_string(&path).await {
                    Ok(v) => v,
                    Err(_) => {
                        let v = token();
                        tokio::fs::write(&path, &v).await?;
                        use std::os::unix::fs::PermissionsExt;
                        tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
                            .await?;
                        v
                    }
                }
            }
        };
        let mut tx = db.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(17042027)")
            .execute(&mut *tx)
            .await?;
        let auth_path = data.join("auth-key");
        let auth_raw = match tokio::fs::read_to_string(&auth_path).await {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let value = token();
                use std::io::Write;
                use std::os::unix::fs::OpenOptionsExt;
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&auth_path)?;
                file.write_all(value.as_bytes())?;
                file.sync_all()?;
                value
            }
            Err(e) => return Err(e.into()),
        };
        let auth_key: [u8; 32] = hex::decode(auth_raw.trim())
            .map_err(Error::internal)?
            .try_into()
            .map_err(|_| Error::internal("auth-key must contain 32 bytes"))?;
        tx.commit().await?;
        let analytics = Arc::new(
            crate::analytics::Analytics::start(
                db.clone(),
                config.analytics.clone(),
                &config.security.trusted_proxies,
                auth_key,
            )
            .await?,
        );
        let process = Arc::new(Semaphore::new(config.processing.concurrency));
        let upload = Arc::new(Semaphore::new(config.processing.upload_concurrency));
        Ok(Self {
            config,
            db,
            redis,
            store,
            data,
            secure: parsed.scheme() == "https",
            public_url,
            process,
            upload,
            setup_hash: hash(key.trim()),
            auth_key,
            analytics,
            _storage_lease: Arc::new(tokio::sync::Mutex::new(storage_lease)),
        })
    }
    pub async fn event(
        &self,
        owner: uuid::Uuid,
        image: Option<&str>,
        kind: &str,
        detail: &str,
        bytes: i64,
    ) {
        let result = sqlx::query(
            "INSERT INTO events(owner_id,image_id,kind,detail,bytes) VALUES($1,$2,$3,$4,$5)",
        )
        .bind(owner)
        .bind(image)
        .bind(kind)
        .bind(detail)
        .bind(bytes)
        .execute(&self.db)
        .await;
        if result.is_err() {
            tracing::error!(kind, "Activity event could not be persisted");
        }
    }
}
