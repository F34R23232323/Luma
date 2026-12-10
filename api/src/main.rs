mod accounts;
mod albums;
mod analytics;
mod auth;
mod branding;
mod community;
mod config;
mod domains;
mod error;
mod files;
mod identity;
mod insights;
mod integrations;
mod library;
mod lifecycle;
mod media;
mod metadata;
mod mfa;
mod oidc;
mod onboarding;
mod operations;
mod organization;
mod passkeys;
mod processing;
mod reports;
mod scanner;
mod sharex;
mod sharing;
mod spaces;
mod state;
mod storage;
mod transforms;
mod uploads;
mod versions;
mod video;
mod worker;
use axum::{
    extract::DefaultBodyLimit,
    http::{HeaderValue, StatusCode},
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Router,
};
use state::App;
use tower_http::trace::TraceLayer;
#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("process") {
        if args.len() != 6 {
            std::process::exit(2);
        }
        let t = serde_json::from_str(&args[4]).unwrap_or_default();
        match processing::child(
            std::path::Path::new(&args[2]),
            std::path::Path::new(&args[3]),
            &t,
            args[5] == "ingest",
        ) {
            Ok(meta) => println!("{}", serde_json::to_string(&meta).unwrap()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "luma_api=info,tower_http=info".into()),
        )
        .init();
    let maintenance = args.get(1).map(String::as_str) == Some("storage");
    let app = match App::init(maintenance).await {
        Ok(s) => s,
        Err(e) => {
            tracing::error!(error=%e.1,"Startup failed");
            std::process::exit(1);
        }
    };
    if maintenance {
        if let Err(e) = storage::run(&app, &args[2..]).await {
            eprintln!("{}", e.1);
            std::process::exit(1);
        }
        return;
    }
    // A database restart drops session locks. Stop rather than keep writing
    // without our lease; the orchestrator will reconnect before serving again.
    let lease = app._storage_lease.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let mut connection = lease.lock().await;
            if sqlx::query("SELECT 1")
                .execute(&mut *connection)
                .await
                .is_err()
            {
                tracing::error!("Storage lease connection lost; restarting is required");
                std::process::exit(1);
            }
        }
    });
    if args.get(1).map(|s| s.as_str()) == Some("worker") {
        if let Err(e) = worker::run(app).await {
            tracing::error!(error=%e.1,"Worker stopped");
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = onboarding::bootstrap(&app).await {
        tracing::error!(error=%e.1,"Unattended setup failed");
        std::process::exit(1);
    }
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin(tower_http::cors::AllowOrigin::list(
            app.config
                .security
                .cors_origins
                .iter()
                .map(|v| v.parse::<HeaderValue>().expect("validated origin")),
        ))
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::HEAD,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderName::from_static("upload-offset"),
            axum::http::header::IF_NONE_MATCH,
        ])
        .expose_headers([
            axum::http::header::ETAG,
            axum::http::header::CONTENT_DISPOSITION,
            axum::http::header::RETRY_AFTER,
            axum::http::HeaderName::from_static("upload-offset"),
        ])
        .max_age(std::time::Duration::from_secs(600));
    let body_limit = app.config.uploads.max_file_bytes as usize + 1024 * 1024;
    let router=Router::new()
 .route("/api/v1/files",get(files::list).post(files::upload))
 .route("/api/v1/files/{id}",get(files::get).delete(files::remove))
 .route("/api/v1/files/{id}/content",get(files::content))
 .route("/api/v1/files/{id}/share",post(files::share).delete(files::revoke))
 .route("/api/v1/branding",get(branding::public)).route("/api/v1/brand-assets/{id}",get(branding::asset))
 .route("/api/v1/admin/branding",get(branding::get).put(branding::save).delete(branding::reset))
 .route("/api/v1/admin/branding/assets",get(branding::assets)).route("/api/v1/admin/branding/assets/{kind}",post(branding::upload)).route("/api/v1/admin/branding/asset/{id}",delete(branding::remove_asset))
 .route("/api/v1/health",get(insights::health))
 .route("/api/v1/public/explore",get(community::explore))
 .route("/api/v1/public/{id}/comments",get(community::comments).post(community::add_comment)).route("/api/v1/public/{id}/comments/{comment}",delete(community::delete_comment))
 .route("/api/v1/requests",get(community::requests).post(community::create_request)).route("/api/v1/requests/{id}",delete(community::revoke_request)).route("/api/v1/requests/{id}/link",get(community::request_link))
 .route("/api/v1/public/requests/{id}",get(community::request_info).post(community::collect))
 .route("/api/v1/public/guest",get(community::guest_info).post(community::guest)).route("/api/v1/public/guest/{id}",delete(community::delete_guest))
 .route("/api/v1/webhooks",get(integrations::hooks).post(integrations::create)).route("/api/v1/webhooks/{id}",patch(integrations::update).delete(integrations::remove))
 .route("/api/v1/webhooks/{id}/rotate",post(integrations::rotate)).route("/api/v1/webhooks/{id}/test",post(integrations::test)).route("/api/v1/webhooks/{id}/deliveries",get(integrations::deliveries)).route("/api/v1/webhooks/{hook}/deliveries/{id}/retry",post(integrations::retry))
 .route("/api/v1/notifications",get(integrations::notifications).patch(integrations::read_notifications)).route("/api/v1/notifications/{id}",delete(integrations::remove_notification))
 .route("/api/v1/domain-host",get(domains::host_info)).route("/api/v1/domains",get(domains::list))
 .route("/api/v1/admin/domains",get(domains::admin_list).post(domains::create)).route("/api/v1/admin/domains/{id}",delete(domains::remove)).route("/api/v1/admin/domains/{id}/verify",post(domains::verify)).route("/api/v1/admin/domains/{id}/health",post(domains::health))
 .route("/api/v1/admin/images",get(operations::images)).route("/api/v1/admin/images/{id}",patch(operations::moderate)).route("/api/v1/admin/images/{id}/preview",get(operations::preview))
 .route("/api/v1/images/{id}/report",post(operations::report)).route("/api/v1/admin/reports",get(operations::reports)).route("/api/v1/admin/reports/{id}",patch(operations::resolve))
 .route("/api/v1/admin/system",get(operations::system)).route("/api/v1/admin/cache",delete(operations::clear_cache))
 .route("/api/v1/admin/jobs",get(operations::jobs)).route("/api/v1/admin/jobs/{id}",post(operations::job)).route("/api/v1/admin/logs",get(operations::logs))
 .route("/api/v1/admin/tokens",get(operations::tokens)).route("/api/v1/admin/tokens/{id}",delete(operations::revoke_token))
 .route("/img/{file}",get(media::deliver)).route("/media/{file}",get(media::deliver)).route("/r/{id}",get(domains::short))
 .route("/api/v1/auth/register",post(lifecycle::register))
 .route("/api/v1/auth/oidc/start",get(oidc::start)).route("/api/v1/auth/oidc/callback",get(oidc::callback)).route("/api/v1/auth/oidc/link",post(oidc::link)).route("/api/v1/auth/oidc",get(oidc::identities))
 .route("/api/v1/auth/reset/request",post(lifecycle::request_reset)).route("/api/v1/auth/reset",post(lifecycle::reset_password))
 .route("/api/v1/auth/verify/request",post(lifecycle::request_verification)).route("/api/v1/auth/verify",post(lifecycle::verify_email))
 .route("/api/v1/auth/mfa",get(mfa::status).delete(mfa::disable)).route("/api/v1/auth/mfa/begin",post(mfa::begin)).route("/api/v1/auth/mfa/confirm",post(mfa::finish)).route("/api/v1/auth/mfa/recovery",post(mfa::regenerate)).route("/api/v1/auth/mfa/login",post(mfa::login))
 .route("/api/v1/auth/passkeys",get(passkeys::list)).route("/api/v1/auth/passkeys/{id}",delete(passkeys::remove)).route("/api/v1/auth/passkeys/register/start",post(passkeys::register_start)).route("/api/v1/auth/passkeys/register/finish",post(passkeys::register_finish)).route("/api/v1/auth/passkeys/login/start",post(passkeys::login_start)).route("/api/v1/auth/passkeys/login/finish",post(passkeys::login_finish))
 .route("/api/v1/account/profile",get(lifecycle::profile).patch(lifecycle::save_profile)).route("/api/v1/account/history",get(lifecycle::history)).route("/api/v1/account/export",get(lifecycle::export)).route("/api/v1/account",delete(lifecycle::delete_account))
 .route("/api/v1/account/tokens",get(identity::tokens).post(identity::create_token)).route("/api/v1/account/tokens/{id}",delete(identity::revoke_token))
 .route("/api/v1/admin/policy",get(identity::get_policy).patch(identity::save_policy)).route("/api/v1/admin/invitations",get(lifecycle::invitations).post(lifecycle::invite)).route("/api/v1/admin/invitations/{id}",delete(lifecycle::revoke_invite))
 .route("/api/v1/admin/roles",get(identity::roles).post(identity::save_role)).route("/api/v1/admin/roles/{name}",delete(identity::delete_role))
 .route("/api/v1/auth/setup/check",post(onboarding::check))
 .route("/api/v1/auth/status",get(auth::status)).route("/api/v1/auth/setup",post(onboarding::setup)).route("/api/v1/auth/login",post(auth::login)).route("/api/v1/auth/logout",post(auth::logout)).route("/api/v1/auth/me",get(auth::me)).route("/api/v1/settings",patch(auth::settings))
 .route("/api/v1/admin/users",post(accounts::create)).route("/api/v1/admin/users/{id}",patch(accounts::update)).route("/api/v1/auth/sessions",get(accounts::sessions)).route("/api/v1/auth/sessions/{id}",delete(accounts::revoke_session).patch(accounts::update_device)).route("/api/v1/auth/password",post(accounts::password))
 .route("/api/v1/upload",post(media::upload))
 .route("/api/v1/uploads/defaults",get(uploads::get_defaults).put(uploads::save_defaults))
 .route("/api/v1/uploads/remote",post(uploads::remote))
 .route("/api/v1/uploads/archive",post(uploads::archive))
 .route("/api/v1/uploads",get(uploads::sessions).post(uploads::start))
 .route("/api/v1/uploads/{id}",get(uploads::status).delete(uploads::cancel).patch(uploads::chunk).layer(DefaultBodyLimit::max(1024*1024)))
 .route("/api/v1/uploads/{id}/complete",post(uploads::finish))
 .route("/api/v1/searches",get(library::searches).post(library::save_search)).route("/api/v1/searches/{id}",delete(library::remove_search))
 .route("/api/v1/tags",get(library::tags).post(library::save_tag).delete(library::remove_tag))
 .route("/api/v1/images/{id}/versions",get(versions::list).post(versions::create)).route("/api/v1/images/{id}/versions/{version}",delete(versions::remove))
 .route("/api/v1/images/{id}/preview",get(media::owner_preview))
 .route("/api/v1/images",get(media::list)).route("/api/v1/images/{id}",get(media::get).patch(media::update).delete(media::delete)).route("/api/v1/trash",delete(media::purge))
 .route("/api/v1/folders/shared",get(spaces::shared_folders)).route("/api/v1/folders/{id}/shared-images",get(spaces::shared_images)).route("/api/v1/folders/{id}/permissions",get(spaces::permissions).post(spaces::set_permission)).route("/api/v1/folders/{id}/archive",get(spaces::folder_archive))
 .route("/api/v1/account/archive",get(spaces::account_archive)).route("/api/v1/collections/{id}/archive",get(spaces::collection_archive))
 .route("/api/v1/folders",get(organization::folders).post(organization::create_folder)).route("/api/v1/folders/{id}",patch(organization::update_folder).delete(organization::delete_folder))
 .route("/api/v1/collections",get(organization::collections).post(organization::create_collection)).route("/api/v1/collections/{id}",delete(organization::delete_collection).patch(spaces::update_collection)).route("/api/v1/collections/{id}/images",post(organization::membership))
 .route("/api/v1/profiles",get(organization::profiles).post(organization::create_profile)).route("/api/v1/profiles/{id}",patch(organization::update_profile).delete(organization::revoke_profile)).route("/api/v1/profiles/{id}/rotate",post(organization::rotate_profile))
 .route("/api/v1/albums",get(albums::list).post(albums::create)).route("/api/v1/albums/{id}",delete(albums::revoke))
 .route("/api/v1/public/albums/{alias}",get(albums::public)).route("/api/v1/public/albums/{alias}/unlock",post(albums::unlock))
 .route("/api/v1/shares/{id}/qr",get(sharing::qr))
 .route("/api/v1/shares",get(sharing::list).post(sharing::create)).route("/api/v1/shares/{id}",delete(sharing::revoke))
 .route("/api/v1/analytics",get(reports::report)).route("/api/v1/public/{id}/visit",post(reports::visit))
 .route("/api/v1/stats",get(insights::stats)).route("/api/v1/admin",get(insights::admin)).route("/api/v1/admin/retry",post(insights::retry_jobs))
 .route("/api/v1/public/{id}",get(media::public_info)).route("/api/v1/openapi.json",get(||async{axum::Json(serde_json::from_str::<serde_json::Value>(include_str!("../openapi.json")).unwrap())}))
 .route("/api/v1/public/share",get(sharing::challenge)).route("/api/v1/public/share/unlock",post(sharing::unlock)).route("/s/{alias}",get(sharing::alias))
 .route("/i/{file}",get(media::deliver)).route("/t/{file}",get(media::thumbnail))
 .fallback(||async{(StatusCode::NOT_FOUND,axum::Json(serde_json::json!({"success":false,"error":"Endpoint not found."}))).into_response()})
 .layer(DefaultBodyLimit::max(body_limit))
 .layer(axum::middleware::from_fn_with_state(app.clone(),identity::token_guard))
 .layer(axum::middleware::from_fn_with_state(app.clone(),analytics::observe))
 .layer(axum::middleware::from_fn_with_state(app.clone(),operations::guard))
 .layer(cors)
 .layer(axum::middleware::from_fn_with_state(app.clone(),domains::guard))
 .layer(axum::middleware::from_fn(|req:axum::extract::Request,next:axum::middleware::Next|async move{
  let mut response=next.run(req).await;
  if response.status().is_client_error() && !response.headers().get("content-type").is_some_and(|v|v.to_str().unwrap_or("").starts_with("application/json")){
   let status=response.status();
   *response.body_mut()=axum::body::Body::from(serde_json::json!({"success":false,"error":status.canonical_reason().unwrap_or("Invalid request")}).to_string());
   response.headers_mut().insert("content-type",HeaderValue::from_static("application/json"));
   response.headers_mut().remove("content-length");
  }
  response.headers_mut().insert("x-content-type-options",HeaderValue::from_static("nosniff"));response.headers_mut().insert("x-frame-options",HeaderValue::from_static("DENY"));
  response.headers_mut().entry("cache-control").or_insert(HeaderValue::from_static("no-store"));response
 }))
 .layer(TraceLayer::new_for_http().make_span_with(|req: &axum::extract::Request| tracing::info_span!("http", method=%req.method(), path=%req.uri().path()))).with_state(app);
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    tracing::info!("Luma API listening on :8080");
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
    .unwrap();
}
