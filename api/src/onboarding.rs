use crate::{
    auth, branding,
    config::Branding,
    error::{Error, Result},
    identity::{self, Policy},
    state::{hash, token, App},
    uploads::Options,
};
use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use object_store::ObjectStoreExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{net::SocketAddr, time::Duration};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct SetupRequest {
    #[serde(flatten)]
    pub credentials: auth::Credentials,
    pub choices: Option<Choices>,
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Choices {
    pub branding: Option<Branding>,
    pub public_url: Option<String>,
    pub storage_provider: Option<String>,
    pub max_upload_bytes: Option<i64>,
    pub registration: Option<String>,
    pub email_verification: Option<bool>,
    pub username_login: Option<bool>,
    pub default_uploads: Option<Options>,
    pub folder_name: Option<String>,
    pub sharex: bool,
    pub sharex_visibility: Option<String>,
}
pub async fn initialized(app: &App) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT completed OR EXISTS(SELECT 1 FROM users) FROM setup_state WHERE id=true",
    )
    .fetch_one(&app.db)
    .await?)
}
fn completed() -> Error {
    Error(
        StatusCode::CONFLICT,
        "Setup has already been completed.".into(),
    )
}
async fn authorize(app: &App, h: &HeaderMap, peer: SocketAddr, key: &str) -> Result<()> {
    auth::csrf(app, h)?;
    auth::rate(app, &format!("setup:{}", peer.ip()), 30, 900).await?;
    if initialized(app).await? {
        return Err(completed());
    }
    if hash(key) != app.setup_hash {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "The setup key is incorrect.".into(),
        ));
    }
    Ok(())
}
#[derive(Deserialize)]
pub struct CheckRequest {
    pub setup_token: String,
}
async fn probes(app: &App) -> Value {
    let database = matches!(
        tokio::time::timeout(
            Duration::from_secs(5),
            sqlx::query("SELECT 1").execute(&app.db)
        )
        .await,
        Ok(Ok(_))
    );
    let redis = matches!(tokio::time::timeout(Duration::from_secs(5), redis::cmd("PING").query_async::<String>(&mut app.redis.clone())).await, Ok(Ok(s)) if s == "PONG");
    let key = object_store::path::Path::from(format!(".setup-check/{}", Uuid::new_v4()));
    let bytes = bytes::Bytes::from_static(b"Luma storage check");
    let storage_result = tokio::time::timeout(Duration::from_secs(10), async {
        app.store
            .put_opts(
                &key,
                bytes.clone().into(),
                object_store::PutOptions {
                    mode: object_store::PutMode::Create,
                    ..Default::default()
                },
            )
            .await?;
        let read = app.store.get(&key).await?.bytes().await?;
        Ok::<_, object_store::Error>(read == bytes)
    })
    .await;
    let removed = matches!(
        tokio::time::timeout(Duration::from_secs(5), app.store.delete(&key)).await,
        Ok(Ok(()))
    );
    let storage = matches!(storage_result, Ok(Ok(true))) && removed;
    json!({"database":database,"redis":redis,"storage":storage,"ready":database && redis && storage})
}
pub async fn check(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(p): Json<CheckRequest>,
) -> Result<Json<Value>> {
    authorize(&app, &h, peer, &p.setup_token).await?;
    Ok(Json(
        json!({"checks":probes(&app).await,"public_url":app.public_url,"storage_provider":app.config.storage.provider,"max_upload_bytes":app.config.uploads.max_file_bytes,"mail_available":identity::mail_available(),"secure":app.secure,"branding":branding::effective(&app).await?,"branding_source":std::env::var("BRANDING_SOURCE").unwrap_or("database".into()),"locked_fields":([("name","APP_NAME"),("accent","ACCENT_COLOR")].into_iter().filter_map(|(field,key)|std::env::var(key).ok().map(|_|field)).collect::<Vec<_>>())}),
    ))
}
async fn initialize(
    app: &App,
    c: auth::Credentials,
    choices: Choices,
    receipt: bool,
) -> Result<(Uuid, Option<Value>)> {
    if initialized(app).await? {
        return Err(completed());
    }
    auth::validate(&c)?;
    let name = c.name.unwrap_or("My workspace".into());
    if name.trim().is_empty() || name.len() > 80 {
        return Err(Error::bad("Name must be 1–80 characters."));
    }
    if choices
        .public_url
        .as_deref()
        .is_some_and(|v| v.trim_end_matches('/') != app.public_url)
        || choices
            .storage_provider
            .as_deref()
            .is_some_and(|v| v != app.config.storage.provider)
    {
        return Err(Error::bad("Public URL and storage are operator-owned. Apply your deployment configuration and restart before completing setup."));
    }
    let mut policy = Policy::load(app).await?;
    if let Some(v) = choices.registration {
        policy.registration = v;
    }
    if let Some(v) = choices.email_verification {
        policy.email_verification = v;
    }
    if let Some(v) = choices.username_login {
        policy.username_login = v;
    }
    if let Some(v) = choices.max_upload_bytes {
        policy.max_upload_bytes = v;
    }
    if !["disabled", "public", "invitation", "approval"].contains(&policy.registration.as_str())
        || !(0..=app.config.uploads.max_file_bytes).contains(&policy.max_upload_bytes)
        || (policy.registration != "disabled"
            && policy.email_verification
            && !identity::mail_available())
    {
        return Err(Error::bad("Choose a valid registration policy and upload limit; verified registration requires configured email delivery."));
    }
    if let Some(v) = choices.default_uploads {
        policy.default_uploads = v;
    }
    if policy.default_uploads.folder.is_some()
        || policy.default_uploads.collection.is_some()
        || !policy.default_uploads.relative_path.is_empty()
    {
        return Err(Error::bad(
            "Instance upload defaults cannot reference personal destinations.",
        ));
    }
    policy.default_uploads.validate(app, Uuid::nil()).await?;
    let mut brand = branding::effective(app).await?;
    if let Some(v) = choices.branding {
        branding::validate(&v)?;
        if v.logo != brand.logo || v.favicon != brand.favicon || v.font != brand.font {
            return Err(Error::bad("Upload branding assets after completing setup."));
        }
        if std::env::var("BRANDING_SOURCE").as_deref() == Ok("file") {
            if json!(v) != json!(brand) {
                return Err(Error::bad("Branding is owned by configuration files."));
            }
        } else {
            if (std::env::var("APP_NAME").is_ok() && v.name != brand.name)
                || (std::env::var("ACCENT_COLOR").is_ok() && v.accent != brand.accent)
            {
                return Err(Error::bad(
                    "A branding environment override controls this field.",
                ));
            }
            brand = v;
        }
    }
    let folder_name = choices.folder_name.filter(|s| !s.trim().is_empty());
    if folder_name
        .as_ref()
        .is_some_and(|s| s.len() > 120 || s.chars().any(|c| c.is_control() || "/\\".contains(c)))
    {
        return Err(Error::bad(
            "Use a folder name of up to 120 characters without slashes.",
        ));
    }
    let profile_visibility = choices.sharex_visibility.unwrap_or("private".into());
    crate::media::visibility(&profile_visibility)?;
    if probes(app).await["ready"] != true {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Database, Redis and storage checks must pass before setup can finish.".into(),
        ));
    }
    let password = identity::password_hash(c.password).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(17042026)")
        .execute(&mut *tx)
        .await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT completed OR EXISTS(SELECT 1 FROM users) FROM setup_state WHERE id=true FOR UPDATE",
    )
    .fetch_one(&mut *tx)
    .await?;
    if exists {
        return Err(completed());
    }
    let owner = Uuid::new_v4();
    sqlx::query("INSERT INTO users(id,name,email,password_hash,role) VALUES($1,$2,$3,$4,'admin')")
        .bind(owner)
        .bind(name.trim())
        .bind(c.email.trim().to_lowercase())
        .bind(password)
        .execute(&mut *tx)
        .await?;
    let folder = if let Some(name) = folder_name {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO folders(id,owner_id,name) VALUES($1,$2,$3)")
            .bind(id)
            .bind(owner)
            .bind(name.trim())
            .execute(&mut *tx)
            .await?;
        Some(id)
    } else {
        None
    };
    let mut personal = policy.default_uploads.clone();
    personal.folder = folder;
    sqlx::query("UPDATE users SET settings=$1 WHERE id=$2")
        .bind(json!({"uploads":personal}))
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE instance_settings SET value=$1,updated_at=now() WHERE id=true")
        .bind(json!(policy))
        .execute(&mut *tx)
        .await?;
    if std::env::var("BRANDING_SOURCE").as_deref() != Ok("file") {
        sqlx::query("INSERT INTO brand_settings(id,value) VALUES(true,$1) ON CONFLICT(id) DO UPDATE SET value=EXCLUDED.value,updated_at=now()").bind(json!(brand)).execute(&mut *tx).await?;
    }
    let sxcu = if choices.sharex {
        let raw = token();
        let mut options = crate::sharex::ProfileOptions::default();
        options.upload = personal;
        options.upload.visibility = profile_visibility.clone();
        sqlx::query("INSERT INTO profiles(id,owner_id,name,folder_id,token_hash,visibility,max_size,options) VALUES($1,$2,'My screenshots',$3,$4,$5,$6,$7)").bind(Uuid::new_v4()).bind(owner).bind(folder).bind(hash(&raw)).bind(profile_visibility).bind(if policy.max_upload_bytes>0{policy.max_upload_bytes}else{app.config.uploads.max_file_bytes}).bind(json!(options)).execute(&mut *tx).await?;
        Some(crate::organization::sxcu(
            app,
            "My screenshots",
            &raw,
            &options,
        ))
    } else {
        None
    };
    if receipt {
        if let Some(config) = &sxcu {
            use std::{io::Write, os::unix::fs::OpenOptionsExt};
            let temp = app.data.join(format!("bootstrap-{}.tmp", Uuid::new_v4()));
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temp)?;
            let result = (|| -> std::io::Result<()> {
                file.write_all(serde_json::to_string_pretty(config)?.as_bytes())?;
                file.sync_all()?;
                std::fs::rename(&temp, app.data.join("bootstrap-sharex.sxcu"))
            })();
            if result.is_err() {
                let _ = std::fs::remove_file(&temp);
            }
            result?;
        }
    }
    sqlx::query("UPDATE setup_state SET completed=true,completed_at=now() WHERE id=true")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    app.analytics.update(&policy);
    app.event(owner, None, "account", "Workspace initialized", 0)
        .await;
    Ok((owner, sxcu))
}
pub async fn setup(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(p): Json<SetupRequest>,
) -> Result<(HeaderMap, Json<Value>)> {
    authorize(
        &app,
        &h,
        peer,
        p.credentials.setup_token.as_deref().unwrap_or(""),
    )
    .await?;
    let (owner, sxcu) =
        initialize(&app, p.credentials, p.choices.unwrap_or_default(), false).await?;
    let (headers, _) = auth::session(&app, owner, &h).await?;
    Ok((headers, Json(json!({"success":true,"sxcu":sxcu}))))
}
pub async fn bootstrap(app: &App) -> Result<()> {
    if initialized(app).await? {
        return Ok(());
    }
    let email = match std::env::var("BOOTSTRAP_ADMIN_EMAIL") {
        Ok(v) if !v.is_empty() => v,
        _ => return Ok(()),
    };
    let password = if let Ok(path) = std::env::var("BOOTSTRAP_PASSWORD_FILE") {
        let value = tokio::fs::read_to_string(path).await?;
        value.trim_end_matches(['\r', '\n']).to_owned()
    } else {
        std::env::var("BOOTSTRAP_ADMIN_PASSWORD").map_err(|_| {
            Error::bad(
                "Unattended setup requires BOOTSTRAP_PASSWORD_FILE or BOOTSTRAP_ADMIN_PASSWORD.",
            )
        })?
    };
    let choices = if let Ok(path) = std::env::var("BOOTSTRAP_CONFIG_FILE") {
        serde_json::from_slice(&tokio::fs::read(path).await?)?
    } else {
        Choices::default()
    };
    let c = auth::Credentials {
        email,
        password,
        name: Some(std::env::var("BOOTSTRAP_ADMIN_NAME").unwrap_or("Administrator".into())),
        setup_token: None,
    };
    match initialize(app, c, choices, true).await {
        Err(e) if e.0 == StatusCode::CONFLICT && initialized(app).await? => Ok(()),
        result => result.map(|_| ()),
    }
}
