use crate::{
    auth,
    error::{Error, Result},
    identity,
    state::{token, App},
};
use axum::{
    extract::{Path, Query, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use hickory_proto::{
    op::{Message, MessageType, OpCode, Query as DnsQuery, ResponseCode},
    rr::{Name, RData, RecordType},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{net::SocketAddr, time::Duration};
use uuid::Uuid;

#[derive(sqlx::FromRow)]
pub struct Domain {
    pub id: Uuid,
    pub hostname: String,
    pub kind: String,
    pub path_prefix: String,
    pub challenge: String,
}
fn hostname(raw: &str) -> Result<String> {
    let s = raw.trim().to_ascii_lowercase();
    if s.len() > 253
        || !s.contains('.')
        || s.parse::<std::net::IpAddr>().is_ok()
        || s.ends_with(".localhost")
        || s.ends_with(".local")
        || s.ends_with(".internal")
        || s.split('.').any(|p| {
            p.is_empty()
                || p.len() > 63
                || p.starts_with('-')
                || p.ends_with('-')
                || !p
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
    {
        return Err(Error::bad(
            "Use a fully qualified public hostname without a scheme, port or path.",
        ));
    }
    Ok(s)
}
pub async fn selected(app: &App, id: Uuid) -> Result<Domain> {
    sqlx::query_as("SELECT id,hostname,kind,path_prefix,challenge,verified_at FROM delivery_domains WHERE id=$1 AND verified_at IS NOT NULL").bind(id).fetch_optional(&app.db).await?.ok_or_else(||Error::bad("Choose a verified delivery domain."))
}
pub async fn list(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let _ = auth::user(&app, &h).await?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'hostname',hostname,'kind',kind,'path_prefix',path_prefix,'healthy',healthy) FROM delivery_domains WHERE verified_at IS NOT NULL ORDER BY hostname").fetch_all(&app.db).await?;
    Ok(Json(json!(rows)))
}
pub async fn admin_list(State(app): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let u = auth::user(&app, &h).await?;
    identity::permission(&app, &u, "admin:domains").await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(d)-'created_by' FROM delivery_domains d ORDER BY created_at DESC",
    )
    .fetch_all(&app.db)
    .await?;
    Ok(Json(
        json!({"domains":rows,"application_url":app.public_url}),
    ))
}
#[derive(Deserialize)]
pub struct Input {
    pub hostname: String,
    pub kind: String,
    pub path_prefix: String,
}
pub async fn create(
    State(app): State<App>,
    h: HeaderMap,
    Json(p): Json<Input>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:domains").await?;
    let host = hostname(&p.hostname)?;
    if Some(host.as_str())
        == url::Url::parse(&app.public_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .as_deref()
    {
        return Err(Error::bad(
            "The application hostname is already trusted and cannot be a delivery domain.",
        ));
    }
    if !(p.kind == "image" && ["/i/", "/img/", "/media/"].contains(&p.path_prefix.as_str())
        || p.kind == "short" && p.path_prefix == "/r/")
    {
        return Err(Error::bad(
            "Choose a supported image or short-link URL pattern.",
        ));
    }
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(73191)")
        .execute(&mut *tx)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM delivery_domains")
        .fetch_one(&mut *tx)
        .await?;
    if count >= 100 {
        return Err(Error::bad(
            "This instance supports up to 100 delivery domains.",
        ));
    }
    let id = Uuid::new_v4();
    let challenge = format!("luma-verification={}", token());
    let added=sqlx::query("INSERT INTO delivery_domains(id,hostname,kind,path_prefix,challenge,created_by) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(hostname) DO NOTHING").bind(id).bind(&host).bind(&p.kind).bind(&p.path_prefix).bind(&challenge).bind(u.id).execute(&mut *tx).await?;
    if added.rows_affected() == 0 {
        return Err(Error::bad("This domain is already configured."));
    }
    tx.commit().await?;
    app.event(
        u.id,
        None,
        "admin",
        "Added a delivery domain awaiting DNS verification",
        0,
    )
    .await;
    Ok(Json(
        json!({"id":id,"hostname":host,"record":format!("_luma.{host}"),"value":challenge}),
    ))
}
async fn txt(name: &str) -> Result<Vec<String>> {
    let resolver = match std::env::var("DNS_RESOLVER") {
        Ok(v) => tokio::net::lookup_host(v)
            .await
            .map_err(|_| Error::bad("Configured DNS resolver is unavailable."))?
            .next()
            .ok_or_else(|| Error::bad("DNS resolver has no address."))?,
        Err(_) => {
            let text = tokio::fs::read_to_string("/etc/resolv.conf").await?;
            let ip = text
                .lines()
                .find_map(|l| l.strip_prefix("nameserver ").map(str::trim))
                .ok_or_else(|| Error::bad("No system DNS resolver is configured."))?;
            SocketAddr::new(
                ip.parse()
                    .map_err(|_| Error::bad("Invalid system DNS resolver."))?,
                53,
            )
        }
    };
    let mut query = Message::new(rand::random(), MessageType::Query, OpCode::Query);
    query.metadata.recursion_desired = true;
    query.add_query(DnsQuery::query(
        // Wire-format DNS names are absolute. Hickory compares that distinction
        // too, so construct an absolute question before validating its echo.
        Name::from_ascii(format!("{}.", name.trim_end_matches('.')))
            .map_err(|_| Error::bad("Invalid DNS name."))?,
        RecordType::TXT,
    ));
    let bytes = query.to_vec().map_err(Error::internal)?;
    let answer = tokio::time::timeout(Duration::from_secs(5), async {
        let socket = tokio::net::UdpSocket::bind(if resolver.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })
        .await?;
        socket.connect(resolver).await?;
        socket.send(&bytes).await?;
        let mut buf = vec![0u8; 65535];
        let n = socket.recv(&mut buf).await?;
        buf.truncate(n);
        let msg = Message::from_vec(&buf).map_err(std::io::Error::other)?;
        if msg.metadata.truncation {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut stream = tokio::net::TcpStream::connect(resolver).await?;
            stream.write_u16(bytes.len() as u16).await?;
            stream.write_all(&bytes).await?;
            let len = stream.read_u16().await? as usize;
            let mut data = vec![0; len];
            stream.read_exact(&mut data).await?;
            return Message::from_vec(&data).map_err(std::io::Error::other);
        }
        Ok::<_, std::io::Error>(msg)
    })
    .await
    .map_err(|_| Error::bad("DNS verification timed out. Check your TXT record and try again."))?
    .map_err(|_| Error::bad("DNS verification could not reach the configured resolver."))?;
    if answer.metadata.id != query.metadata.id
        || answer.metadata.message_type != MessageType::Response
        || answer.metadata.op_code != OpCode::Query
        || answer.queries != query.queries
        || answer.metadata.response_code != ResponseCode::NoError
    {
        return Err(Error::bad(
            "DNS did not return a matching TXT response. Allow time for propagation.",
        ));
    }
    Ok(answer
        .answers
        .iter()
        .filter(|r| r.name == query.queries[0].name)
        .filter_map(|r| match &r.data {
            RData::TXT(t) => Some(
                t.txt_data
                    .iter()
                    .flat_map(|b| b.iter().copied())
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .filter_map(|b| String::from_utf8(b).ok())
        .collect())
}
pub async fn verify(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:domains").await?;
    auth::rate(&app, &format!("verify-domain:{id}"), 10, 900).await?;
    let d:Domain=sqlx::query_as("SELECT id,hostname,kind,path_prefix,challenge,verified_at FROM delivery_domains WHERE id=$1").bind(id).fetch_optional(&app.db).await?.ok_or_else(Error::missing)?;
    let result = txt(&format!("_luma.{}", d.hostname)).await;
    if !result
        .as_ref()
        .is_ok_and(|records| records.contains(&d.challenge))
    {
        sqlx::query("UPDATE delivery_domains SET verified_at=NULL,healthy=false WHERE id=$1")
            .bind(id)
            .execute(&app.db)
            .await?;
        return Err(result.err().unwrap_or_else(||Error::bad("The required TXT value was not found. Copy the complete challenge and retry after DNS propagation.")));
    }
    sqlx::query("UPDATE delivery_domains SET verified_at=now() WHERE id=$1")
        .bind(id)
        .execute(&app.db)
        .await?;
    app.event(u.id, None, "admin", "Verified delivery domain ownership", 0)
        .await;
    Ok(Json(json!({"verified":true})))
}
pub async fn health(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:domains").await?;
    auth::rate(&app, &format!("health-domain:{id}"), 5, 300).await?;
    let d = selected(&app, id).await?;
    let check=async{let url=format!("https://{}/.well-known/luma-domain",d.hostname);let mut response=crate::uploads::safe_response(&url).await?;if response.url().as_str()!=url{return Err(Error::bad("The delivery domain redirected. Serve its verification endpoint directly over HTTPS."));}let mut data=Vec::new();while let Some(chunk)=response.chunk().await.map_err(|_|Error::bad("Domain health response was interrupted."))?{if data.len()+chunk.len()>1024{return Err(Error::bad("Unexpected domain health response."));}data.extend_from_slice(&chunk);}if data!=d.id.to_string().as_bytes(){return Err(Error::bad("HTTPS works, but this hostname is not routed to this Luma instance."));}Ok::<_,Error>(())}.await;
    let healthy = check.is_ok();
    let error = check.err().map(|e| e.1);
    sqlx::query(
        "UPDATE delivery_domains SET checked_at=now(),healthy=$2,health_error=$3 WHERE id=$1",
    )
    .bind(id)
    .bind(healthy)
    .bind(&error)
    .execute(&app.db)
    .await?;
    Ok(Json(json!({"healthy":healthy,"error":error})))
}
pub async fn remove(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let u = auth::write_user(&app, &h).await?;
    identity::permission(&app, &u, "admin:domains").await?;
    sqlx::query("DELETE FROM delivery_domains WHERE id=$1")
        .bind(id)
        .execute(&app.db)
        .await?;
    app.event(
        u.id,
        None,
        "admin",
        "Removed a delivery domain; existing image IDs are unchanged",
        0,
    )
    .await;
    Ok(Json(json!({"success":true})))
}
fn canonical_host(raw: &str) -> Result<String> {
    let authority = raw
        .parse::<axum::http::uri::Authority>()
        .map_err(|_| Error::bad("Invalid request host."))?;
    if authority.as_str().contains('@') {
        return Err(Error::bad("Invalid request host."));
    }
    Ok(authority.as_str().to_ascii_lowercase())
}
async fn classify(app: &App, raw: &str) -> Result<(String, Option<Domain>)> {
    let host = canonical_host(raw)?;
    let primary = url::Url::parse(&app.public_url).map_err(Error::internal)?;
    let authority = &primary[url::Position::BeforeHost..url::Position::AfterPort];
    let internals = std::env::var("INTERNAL_HOSTS")
        .unwrap_or_else(|_| "api:8080,localhost:8080,127.0.0.1:8080".into());
    if host == authority || internals.split(',').any(|v| v.trim() == host) {
        return Ok(("application".into(), None));
    }
    let hostname = host.strip_suffix(":443").unwrap_or(&host);
    let d:Option<Domain>=sqlx::query_as("SELECT id,hostname,kind,path_prefix,challenge,verified_at FROM delivery_domains WHERE hostname=$1 AND verified_at IS NOT NULL").bind(hostname).fetch_optional(&app.db).await?;
    match d {
        Some(d) => Ok(("delivery".into(), Some(d))),
        None => Err(Error(
            StatusCode::MISDIRECTED_REQUEST,
            "This hostname is not verified for this instance.".into(),
        )),
    }
}
#[derive(Deserialize)]
pub struct HostQuery {
    pub host: String,
}
pub async fn host_info(State(app): State<App>, Query(q): Query<HostQuery>) -> Result<Json<Value>> {
    let (kind, _) = classify(&app, &q.host).await?;
    Ok(Json(json!({"kind":kind,"application_url":app.public_url})))
}
pub async fn guard(State(app): State<App>, mut req: Request, next: Next) -> Result<Response> {
    let raw = req
        .headers()
        .get("host")
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| Error::bad("A valid Host header is required."))?;
    let (_, domain) = classify(&app, raw).await?;
    if let Some(d) = domain {
        let path = req.uri().path();
        if path == "/.well-known/luma-domain" && req.method() == "GET" {
            return Ok((
                [
                    ("cache-control", "no-store"),
                    ("content-type", "text/plain; charset=utf-8"),
                ],
                d.id.to_string(),
            )
                .into_response());
        }
        let allowed = if d.kind == "short" {
            path.starts_with("/r/") || path.starts_with("/s/")
        } else {
            path.starts_with(&d.path_prefix) || path.starts_with("/t/")
        };
        if !allowed || !matches!(req.method().as_str(), "GET" | "HEAD") {
            return Err(Error(
                StatusCode::MISDIRECTED_REQUEST,
                "Use the primary application URL to sign in or manage images.".into(),
            ));
        }
        req.headers_mut().remove("cookie");
        req.headers_mut().remove("authorization");
        let mut response = next.run(req).await;
        response.headers_mut().remove("set-cookie");
        response.headers_mut().insert(
            "referrer-policy",
            axum::http::HeaderValue::from_static("no-referrer"),
        );
        return Ok(response);
    }
    Ok(next.run(req).await)
}
pub async fn short(
    State(app): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<crate::processing::Transform>,
) -> Result<Response> {
    let ext: Option<String> = sqlx::query_scalar("SELECT extension FROM images WHERE id=$1")
        .bind(&id)
        .fetch_optional(&app.db)
        .await?;
    crate::media::deliver(
        State(app),
        h,
        Path(format!("{id}.{}", ext.ok_or_else(Error::missing)?)),
        Query(q),
    )
    .await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_domain_names() {
        for s in [
            "localhost",
            "127.0.0.1",
            "https://img.example.com",
            "img.example.com:8443",
            "-bad.example.com",
            "img.local",
            "img..example.com",
            "a.example.com/evil",
        ] {
            assert!(hostname(s).is_err(), "{s}");
        }
        assert_eq!(
            hostname("Images.Example.COM").ok().unwrap(),
            "images.example.com"
        );
        assert!(hostname("xn--bcher-kva.example").is_ok());
    }
}

pub async fn profile_urls(
    app: &App,
    extra: &crate::sharex::ProfileOptions,
    result: &mut Value,
) -> Result<()> {
    let id = result["id"]
        .as_str()
        .ok_or_else(|| Error::internal("Upload result missing ID"))?
        .to_owned();
    let (extension, visibility, custom_slug): (String, String, Option<String>) =
        sqlx::query_as("SELECT extension,visibility,custom_slug FROM images WHERE id=$1")
            .bind(&id)
            .fetch_one(&app.db)
            .await?;
    let mut short = format!("{}/r/{id}", app.public_url);
    let direct_slug = custom_slug.as_deref().unwrap_or(&id);
    if visibility != "private" {
        if let Some(domain_id) = extra.domain_id {
            let d:Option<Domain>=sqlx::query_as("SELECT id,hostname,kind,path_prefix,challenge,verified_at FROM delivery_domains WHERE id=$1 AND verified_at IS NOT NULL").bind(domain_id).fetch_optional(&app.db).await?;
            if let Some(d) = d {
                if d.kind == "short" {
                    short = format!("https://{}/r/{id}", d.hostname);
                } else {
                    result["direct_url"] = json!(format!(
                        "https://{}{}{direct_slug}.{extension}",
                        d.hostname, d.path_prefix
                    ));
                    result["thumbnail_url"] = json!(format!("https://{}/t/{id}.webp", d.hostname));
                }
            }
        }
    }
    result["short_url"] = json!(short);
    result["url"] = match extra.url_kind.as_str() {
        "viewer" => result["viewer_url"].clone(),
        "short" => result["short_url"].clone(),
        _ => result["direct_url"].clone(),
    };
    Ok(())
}
