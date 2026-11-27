use crate::{
    config,
    error::{Error, Result},
    identity::Policy,
    state::App,
};
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use ipnet::IpNet;
use serde_json::Value;
use sha2::Sha256;
use sqlx::{PgPool, Postgres, QueryBuilder};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, RwLock,
    },
    time::{Duration, Instant},
};
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Clone)]
pub struct Delivery {
    pub owner: Uuid,
    pub image: String,
    pub folder: Option<Uuid>,
    pub kind: &'static str,
    pub bytes: i64,
    pub format: String,
    pub cache: &'static str,
}
#[derive(Clone, Copy)]
struct Settings {
    enabled: bool,
    referrers: bool,
    geography: bool,
}
struct Observation {
    delivery: Delivery,
    status: i16,
    visitor: Option<String>,
    bot: bool,
    referrer: String,
    browser: &'static str,
    os: &'static str,
    device: &'static str,
    country: Option<String>,
    elapsed: i32,
    at: DateTime<Utc>,
}
pub struct Analytics {
    sender: mpsc::Sender<Observation>,
    settings: Arc<RwLock<Settings>>,
    revision: Arc<AtomicU64>,
    base: config::Analytics,
    trusted: Vec<IpNet>,
    geo: Option<maxminddb::Reader<Vec<u8>>>,
    key: [u8; 32],
    pub dropped: Arc<AtomicU64>,
}
impl Analytics {
    pub async fn start(
        db: PgPool,
        base: config::Analytics,
        trusted: &[String],
        key: [u8; 32],
    ) -> Result<Self> {
        let trusted = trusted
            .iter()
            .map(|s| {
                s.parse::<IpNet>()
                    .map_err(|_| Error::bad("TRUSTED_PROXIES must contain exact IP/CIDR ranges."))
            })
            .collect::<Result<Vec<_>>>()?;
        if trusted.iter().any(|n| n.prefix_len() == 0) {
            return Err(Error::bad(
                "Trust specific reverse-proxy ranges, never every address.",
            ));
        }
        let geo = match std::env::var("GEOIP_DATABASE") {
            Ok(path) if !path.is_empty() => {
                Some(maxminddb::Reader::open_readfile(path).map_err(|_| {
                    Error::bad("The configured country database could not be opened.")
                })?)
            }
            _ => None,
        };
        let value: Value = sqlx::query_scalar("SELECT value FROM instance_settings WHERE id=true")
            .fetch_one(&db)
            .await?;
        let policy: Policy = serde_json::from_value(value)?;
        let settings = Arc::new(RwLock::new(Self::effective(&base, &policy)));
        let (sender, mut receiver) = mpsc::channel::<Observation>(2048);
        let dropped = Arc::new(AtomicU64::new(0));
        let worker_dropped = dropped.clone();
        let refresh = settings.clone();
        let revision = Arc::new(AtomicU64::new(0));
        let background_revision = revision.clone();
        let base2 = base.clone();
        tokio::spawn(async move {
            let mut refresh_timer = tokio::time::interval(Duration::from_secs(5));
            loop {
                tokio::select! {
                    _=refresh_timer.tick()=>{
                     let observed_revision=background_revision.load(Ordering::Acquire);
                      if let Ok(value)=sqlx::query_scalar::<_,Value>("SELECT value FROM instance_settings WHERE id=true").fetch_one(&db).await{if let Ok(policy)=serde_json::from_value::<Policy>(value){if let Ok(mut current)=refresh.write(){if background_revision.load(Ordering::Acquire)==observed_revision{*current=Self::effective(&base2,&policy);}}}}
                 },
                 first=receiver.recv()=>{
                  let Some(first)=first else{break};
                  let mut batch=vec![first];
                  while batch.len()<64 {match receiver.try_recv(){Ok(row)=>batch.push(row),Err(_)=>break}}
                  let count=batch.len() as u64;
                  if let Err(error)=persist(&db,batch).await{worker_dropped.fetch_add(count,Ordering::Relaxed);tracing::warn!(status=%error.0,"Analytics batch was dropped");}
                 }
                }
            }
        });
        Ok(Self {
            sender,
            settings,
            revision,
            base,
            trusted,
            geo,
            key,
            dropped,
        })
    }
    fn effective(base: &config::Analytics, p: &Policy) -> Settings {
        Settings {
            enabled: base.enabled && p.analytics,
            referrers: base.referrers && p.analytics_referrers,
            geography: p.analytics_geo,
        }
    }
    pub fn update(&self, p: &Policy) {
        if let Ok(mut s) = self.settings.write() {
            self.revision.fetch_add(1, Ordering::Release);
            *s = Self::effective(&self.base, p);
        }
    }
    pub fn status(&self) -> Value {
        let s = self.settings.read().ok().map(|v| *v);
        serde_json::json!({"enabled":s.is_some_and(|v|v.enabled),"referrers":s.is_some_and(|v|v.referrers),"geography":s.is_some_and(|v|v.geography)&&self.geo.is_some(),"country_database":self.geo.is_some(),"anonymized":self.base.anonymize,"retention_days":self.base.retention_days,"trusted_proxy_ranges":self.trusted.len()})
    }
    pub fn rate_key(&self, peer: IpAddr, headers: &HeaderMap) -> String {
        let ip = client_ip(peer, headers, &self.trusted);
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).expect("valid HMAC key");
        mac.update(format!("rate|{}|{ip}", Utc::now().format("%Y-%m-%d")).as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }
    fn record(
        &self,
        delivery: Delivery,
        status: StatusCode,
        headers: &HeaderMap,
        peer: Option<IpAddr>,
        elapsed: Duration,
    ) {
        let Some(settings) = self.settings.read().ok().map(|s| *s).filter(|s| s.enabled) else {
            return;
        };
        let ip = peer.map(|p| client_ip(p, headers, &self.trusted));
        let agent = headers
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .chars()
            .take(512)
            .collect::<String>()
            .to_ascii_lowercase();
        let (browser, os, device, bot) = classify_agent(&agent);
        let at = Utc::now();
        let visitor = ip.map(|ip| {
            let address = if self.base.anonymize {
                mask(ip)
            } else {
                ip.to_string()
            };
            let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).expect("valid HMAC key");
            mac.update(
                format!(
                    "{}|{address}|{browser}|{os}|{device}",
                    at.format("%Y-%m-%d")
                )
                .as_bytes(),
            );
            hex::encode(&mac.finalize().into_bytes()[..16])
        });
        let referrer = if settings.referrers {
            headers
                .get("referer")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| url::Url::parse(v).ok())
                .filter(|u| ["https", "http"].contains(&u.scheme()))
                .and_then(|u| {
                    u.domain()
                        .filter(|d| d.len() <= 253)
                        .map(str::to_ascii_lowercase)
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        let country = if settings.geography {
            ip.and_then(|ip| {
                self.geo
                    .as_ref()
                    .and_then(|db| db.lookup(ip).ok())
                    .and_then(|result| result.decode::<maxminddb::geoip2::Country>().ok().flatten())
                    .and_then(|c| c.country.iso_code)
                    .map(str::to_owned)
            })
        } else {
            None
        };
        let row = Observation {
            delivery,
            status: status.as_u16() as i16,
            visitor,
            bot,
            referrer,
            browser,
            os,
            device,
            country,
            elapsed: elapsed.as_millis().min(i32::MAX as u128) as i32,
            at,
        };
        if self.sender.try_send(row).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}
fn client_ip(peer: IpAddr, headers: &HeaderMap, trusted: &[IpNet]) -> IpAddr {
    let is_trusted = |ip: IpAddr| trusted.iter().any(|net| net.contains(&ip));
    if !is_trusted(peer) {
        return peer;
    }
    let Some(raw) = headers
        .get("x-forwarded-for")
        .and_then(|h| h.to_str().ok())
        .filter(|v| v.len() <= 1024)
    else {
        return peer;
    };
    let hops = raw
        .split(',')
        .map(|s| s.trim().parse::<IpAddr>())
        .collect::<std::result::Result<Vec<_>, _>>();
    let Ok(hops) = hops else { return peer };
    if hops.len() > 16 {
        return peer;
    }
    let mut current = peer;
    for hop in hops.into_iter().rev() {
        if !is_trusted(current) {
            break;
        }
        current = hop;
    }
    current
}
fn mask(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(ip) => {
            let b = ip.octets();
            format!("{}.{}.{}.0/24", b[0], b[1], b[2])
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            format!("{:x}:{:x}:{:x}::/48", s[0], s[1], s[2])
        }
    }
}
fn classify_agent(agent: &str) -> (&'static str, &'static str, &'static str, bool) {
    let bot = agent.is_empty()
        || [
            "bot",
            "spider",
            "crawler",
            "curl/",
            "wget/",
            "python-",
            "headlesschrome",
            "preview",
            "facebookexternalhit",
            "discord",
            "slack",
        ]
        .iter()
        .any(|s| agent.contains(s));
    let browser = if bot {
        "Automated"
    } else if agent.contains("edg/") {
        "Edge"
    } else if agent.contains("opr/") {
        "Opera"
    } else if agent.contains("firefox") || agent.contains("fxios") {
        "Firefox"
    } else if agent.contains("chrome") || agent.contains("crios") {
        "Chrome"
    } else if agent.contains("safari") {
        "Safari"
    } else {
        "Other"
    };
    let os = if agent.contains("android") {
        "Android"
    } else if agent.contains("iphone") || agent.contains("ipad") {
        "iOS"
    } else if agent.contains("windows") {
        "Windows"
    } else if agent.contains("mac os") {
        "macOS"
    } else if agent.contains("linux") {
        "Linux"
    } else {
        "Other"
    };
    let device = if bot {
        "Automated"
    } else if agent.contains("ipad")
        || agent.contains("tablet")
        || (agent.contains("android") && !agent.contains("mobile"))
    {
        "Tablet"
    } else if agent.contains("mobile") || agent.contains("iphone") {
        "Phone"
    } else {
        "Desktop"
    };
    (browser, os, device, bot)
}
pub async fn observe(State(app): State<App>, req: Request, next: Next) -> Response {
    let head = req.method() == axum::http::Method::HEAD;
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|p| p.0.ip());
    let headers = req.headers().clone();
    let start = Instant::now();
    let mut response = next.run(req).await;
    if let Some(mut delivery) = response.extensions_mut().remove::<Delivery>() {
        if head {
            delivery.bytes = 0;
        }
        let share = if head {
            None
        } else {
            response
                .extensions_mut()
                .remove::<crate::sharing::PendingCount>()
        };
        if let Err(error) =
            crate::operations::reserve_delivery(&app, delivery.owner, delivery.bytes, share).await
        {
            return error.into_response();
        }
        app.analytics
            .record(delivery, response.status(), &headers, peer, start.elapsed());
    }
    response
}
async fn persist(db: &PgPool, batch: Vec<Observation>) -> Result<()> {
    let mut tx = db.begin().await?;
    let mut q=QueryBuilder::<Postgres>::new("INSERT INTO delivery_events(owner_id,image_id,folder_id,kind,status,bytes,visitor,bot,referrer,browser,os,device,country,cache,format,elapsed_ms,created_at) SELECT v.* FROM (");
    q.push_values(&batch, |mut b, r| {
        b.push_bind(r.delivery.owner)
            .push_bind(&r.delivery.image)
            .push_bind(r.delivery.folder)
            .push_bind(r.delivery.kind)
            .push_bind(r.status)
            .push_bind(r.delivery.bytes)
            .push_bind(&r.visitor)
            .push_bind(r.bot)
            .push_bind(&r.referrer)
            .push_bind(r.browser)
            .push_bind(r.os)
            .push_bind(r.device)
            .push_bind(&r.country)
            .push_bind(r.delivery.cache)
            .push_bind(&r.delivery.format)
            .push_bind(r.elapsed)
            .push_bind(r.at);
    });
    q.push(") AS v(owner_id,image_id,folder_id,kind,status,bytes,visitor,bot,referrer,browser,os,device,country,cache,format,elapsed_ms,created_at) JOIN users u ON u.id=v.owner_id");
    q.build().execute(&mut *tx).await?;
    let served: Vec<_> = batch
        .iter()
        .filter(|r| r.status == 200 && r.delivery.kind != "viewer")
        .collect();
    if !served.is_empty() {
        let mut events = QueryBuilder::<Postgres>::new(
            "INSERT INTO events(owner_id,image_id,kind,bytes,created_at) SELECT v.* FROM (",
        );
        events.push_values(&served, |mut b, r| {
            b.push_bind(r.delivery.owner)
                .push_bind(&r.delivery.image)
                .push_bind(if r.delivery.kind == "download" {
                    "download"
                } else {
                    "request"
                })
                .push_bind(r.delivery.bytes)
                .push_bind(r.at);
        });
        events
            .push(")AS v(owner_id,image_id,kind,bytes,created_at) JOIN users u ON u.id=v.owner_id");
        events.build().execute(&mut *tx).await?;
        let mut counts = HashMap::<String, (i64, i64)>::new();
        for r in served {
            let c = counts.entry(r.delivery.image.clone()).or_default();
            c.0 += 1;
            c.1 += i64::from(r.delivery.kind == "download");
        }
        let mut update = QueryBuilder::<Postgres>::new(
            "UPDATE images i SET views=i.views+v.requests,downloads=i.downloads+v.downloads FROM (",
        );
        update.push_values(counts.iter(), |mut b, (id, (requests, downloads))| {
            b.push_bind(id).push_bind(*requests).push_bind(*downloads);
        });
        update.push(") AS v(id,requests,downloads) WHERE i.id=v.id");
        update.build().execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trusted_proxy_chain() {
        let trusted = vec!["10.0.0.0/24".parse().unwrap()];
        let mut h = HeaderMap::new();
        h.insert(
            "x-forwarded-for",
            "1.2.3.4, 203.0.113.8, 10.0.0.4".parse().unwrap(),
        );
        assert_eq!(
            client_ip("10.0.0.2".parse().unwrap(), &h, &trusted).to_string(),
            "203.0.113.8"
        );
        assert_eq!(
            client_ip("192.0.2.4".parse().unwrap(), &h, &trusted).to_string(),
            "192.0.2.4"
        );
        h.insert("x-forwarded-for", "invalid".parse().unwrap());
        assert_eq!(
            client_ip("10.0.0.2".parse().unwrap(), &h, &trusted).to_string(),
            "10.0.0.2"
        );
    }
    #[test]
    fn privacy_and_agents() {
        assert_eq!(mask("192.0.2.44".parse().unwrap()), "192.0.2.0/24");
        assert_eq!(
            mask("2001:db8:1234:5678::1".parse().unwrap()),
            "2001:db8:1234::/48"
        );
        assert!(classify_agent("googlebot/2.1").3);
        assert_eq!(classify_agent("mozilla safari iphone mobile").2, "Phone");
    }
}
