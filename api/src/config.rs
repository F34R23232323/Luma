use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub app: Application,
    pub storage: Storage,
    pub security: Security,
    pub uploads: Uploads,
    pub branding: Branding,
    pub analytics: Analytics,
    pub processing: Processing,
}
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Application {
    pub public_url: String,
}
impl Default for Application {
    fn default() -> Self {
        Self {
            public_url: "http://localhost:3000".into(),
        }
    }
}
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Storage {
    pub provider: String,
    pub deduplication: String,
}
impl Default for Storage {
    fn default() -> Self {
        Self {
            provider: "local".into(),
            deduplication: "owner".into(),
        }
    }
}
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Security {
    pub session_days: i32,
    pub login_attempts: i64,
    pub trusted_proxies: Vec<String>,
    pub clamav_address: Option<String>,
    pub cors_origins: Vec<String>,
}
impl Default for Security {
    fn default() -> Self {
        Self {
            session_days: 7,
            login_attempts: 15,
            trusted_proxies: vec![],
            clamav_address: None,
            cors_origins: vec![],
        }
    }
}
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Uploads {
    pub max_file_bytes: i64,
}
impl Default for Uploads {
    fn default() -> Self {
        Self {
            max_file_bytes: 20 * 1024 * 1024,
        }
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Branding {
    pub name: String,
    pub accent: String,
    pub background: Option<String>,
    pub description: String,
    pub login_heading: String,
    pub login_subtitle: String,
    pub footer: String,
    pub support_url: String,
    pub terms_url: String,
    pub privacy_url: String,
    pub social_links: Vec<BrandLink>,
    pub default_theme: String,
    pub logo: Option<uuid::Uuid>,
    pub favicon: Option<uuid::Uuid>,
    pub font: Option<uuid::Uuid>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BrandLink {
    pub label: String,
    pub url: String,
}
impl Default for Branding {
    fn default() -> Self {
        Self {
            name: "Luma".into(),
            accent: "#b7a1ff".into(),
            background: None,
            description: "A little space for your images.".into(),
            login_heading: "Your images.\nA place to belong.".into(),
            login_subtitle: "A thoughtful home for the things you create.".into(),
            footer: "Made for the way you create.".into(),
            support_url: String::new(),
            terms_url: String::new(),
            privacy_url: String::new(),
            social_links: vec![],
            default_theme: "midnight".into(),
            logo: None,
            favicon: None,
            font: None,
        }
    }
}
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Analytics {
    pub retention_days: i32,
    pub enabled: bool,
    pub anonymize: bool,
    pub referrers: bool,
}
impl Default for Analytics {
    fn default() -> Self {
        Self {
            retention_days: 90,
            enabled: true,
            anonymize: true,
            referrers: true,
        }
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Processing {
    pub input_pixels: u64,
    pub output_pixels: u64,
    pub animation_pixels: u64,
    pub max_frames: u32,
    pub gif_max_frames: u32,
    pub gif_pixels: u64,
    pub output_bytes: u64,
    pub timeout_seconds: u64,
    pub concurrency: usize,
    pub upload_concurrency: usize,
    pub cache_bytes: u64,
    pub cache_days: u64,
}
impl Default for Processing {
    fn default() -> Self {
        Self {
            input_pixels: 24_000_000,
            output_pixels: 16_000_000,
            animation_pixels: 48_000_000,
            max_frames: 100,
            gif_max_frames: 6000,
            gif_pixels: 6_000_000_000,
            output_bytes: 40 * 1024 * 1024,
            timeout_seconds: 20,
            concurrency: 2,
            upload_concurrency: 4,
            cache_bytes: 512 * 1024 * 1024,
            cache_days: 7,
        }
    }
}
impl Processing {
    pub fn valid(&self) -> bool {
        (1..=24_000_000).contains(&self.input_pixels)
            && (1..=16_000_000).contains(&self.output_pixels)
            && (1..=48_000_000).contains(&self.animation_pixels)
            && (1..=100).contains(&self.max_frames)
            && (1..=6000).contains(&self.gif_max_frames)
            && (1..=6_000_000_000).contains(&self.gif_pixels)
            && (1024..=40 * 1024 * 1024).contains(&self.output_bytes)
            && (1..=60).contains(&self.timeout_seconds)
            && (1..=4).contains(&self.concurrency)
            && (1..=8).contains(&self.upload_concurrency)
            && self.cache_bytes <= 10 * 1024 * 1024 * 1024
            && (1..=30).contains(&self.cache_days)
    }
}
impl Config {
    pub fn load() -> Result<Self> {
        let dir = std::env::var("CONFIG_DIR").unwrap_or("/config".into());
        let mut values = toml::Table::new();
        for name in [
            "app",
            "storage",
            "security",
            "uploads",
            "branding",
            "analytics",
            "processing",
        ] {
            let path = Path::new(&dir).join(format!("{name}.toml"));
            if path.exists() {
                let parsed: toml::Table =
                    toml::from_str(&std::fs::read_to_string(&path)?).map_err(Error::internal)?;
                for (k, v) in parsed {
                    if values.insert(k.clone(), v).is_some() {
                        return Err(Error::bad(format!("Duplicate configuration section: {k}")));
                    }
                }
            }
        }
        let mut c: Self = toml::Value::Table(values)
            .try_into()
            .map_err(Error::internal)?;
        if let Ok(v) = std::env::var("PUBLIC_URL") {
            c.app.public_url = v;
        }
        if let Ok(v) = std::env::var("STORAGE_PROVIDER") {
            c.storage.provider = v;
        }
        if let Ok(v) = std::env::var("STORAGE_DEDUPLICATION") {
            c.storage.deduplication = v;
        }
        if let Ok(v) = std::env::var("CORS_ORIGINS") {
            c.security.cors_origins = v
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if let Ok(v) = std::env::var("CLAMAV_ADDRESS") {
            c.security.clamav_address = (!v.trim().is_empty()).then_some(v);
        }
        if let Ok(v) = std::env::var("SESSION_DAYS") {
            c.security.session_days = v.parse().map_err(Error::internal)?;
        }
        if let Ok(v) = std::env::var("LOGIN_ATTEMPTS") {
            c.security.login_attempts = v.parse().map_err(Error::internal)?;
        }
        if let Ok(v) = std::env::var("TRUSTED_PROXIES") {
            c.security.trusted_proxies = v
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if let Ok(v) = std::env::var("ANALYTICS_ENABLED") {
            c.analytics.enabled = v.parse().map_err(Error::internal)?;
        }
        if let Ok(v) = std::env::var("ANALYTICS_ANONYMIZE") {
            c.analytics.anonymize = v.parse().map_err(Error::internal)?;
        }
        if let Ok(v) = std::env::var("MAX_UPLOAD_BYTES") {
            c.uploads.max_file_bytes = v.parse().map_err(Error::internal)?;
        }
        if let Ok(v) = std::env::var("APP_NAME") {
            c.branding.name = v;
        }
        if let Ok(v) = std::env::var("ACCENT_COLOR") {
            c.branding.accent = v;
        }
        if let Ok(v) = std::env::var("ANALYTICS_RETENTION_DAYS") {
            c.analytics.retention_days = v.parse().map_err(Error::internal)?;
        }
        if !c.processing.valid()
            || !(1..=30).contains(&c.security.session_days)
            || !(1..=100).contains(&c.security.login_attempts)
            || !(1..=365).contains(&c.analytics.retention_days)
            || !(1024..=20 * 1024 * 1024).contains(&c.uploads.max_file_bytes)
            || !["local", "s3"].contains(&c.storage.provider.as_str())
            || !["owner", "none"].contains(&c.storage.deduplication.as_str())
            || c.branding.name.trim().is_empty()
            || c.branding.name.len() > 40
            || c.branding.accent.len() != 7
            || !c.branding.accent.starts_with('#')
            || !c.branding.accent[1..]
                .chars()
                .all(|v| v.is_ascii_hexdigit())
        {
            return Err(Error::bad(
                "Configuration values are outside supported bounds.",
            ));
        }
        if c.security.cors_origins.len() > 32
            || c.security.cors_origins.iter().any(|v| {
                !url::Url::parse(v).is_ok_and(|u| {
                    ["http", "https"].contains(&u.scheme())
                        && u.host_str().is_some()
                        && u.username().is_empty()
                        && u.password().is_none()
                        && u.origin().ascii_serialization() == *v
                })
            })
        {
            return Err(Error::bad("CORS origins must be exact HTTP or HTTPS origins, without credentials, paths or wildcards."));
        }
        crate::branding::validate(&c.branding)?;
        if std::env::var("BRANDING_SOURCE").is_ok_and(|v| v != "file" && v != "database") {
            return Err(Error::bad("BRANDING_SOURCE must be file or database."));
        }
        Ok(c)
    }
}
