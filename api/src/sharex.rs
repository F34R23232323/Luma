use crate::{
    error::{Error, Result},
    media,
    organization::Profile,
    state::App,
    uploads::Options,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProfileOptions {
    pub upload: Options,
    pub rules: Vec<Rule>,
    pub metadata: BTreeMap<String, String>,
    pub url_kind: String,
    pub domain_id: Option<Uuid>,
    pub video_gif: String,
}
impl Default for ProfileOptions {
    fn default() -> Self {
        Self {
            upload: Options::default(),
            rules: vec![],
            metadata: BTreeMap::new(),
            url_kind: "direct".into(),
            domain_id: None,
            video_gif: "fast".into(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub kind: String,
    pub pattern: String,
    pub key: String,
    pub folder_id: Option<Uuid>,
    pub subpath: String,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            kind: "mime".into(),
            pattern: "image/gif".into(),
            key: String::new(),
            folder_id: None,
            subpath: String::new(),
        }
    }
}
impl ProfileOptions {
    pub async fn validate(&self, app: &App, owner: Uuid) -> Result<()> {
        self.upload.validate(app, owner).await?;
        if self.video_gif != "disabled" && crate::video::preset(&self.video_gif).is_none() {
            return Err(Error::bad(
                "Choose Fast, Balanced, Detail or Disabled recording conversion.",
            ));
        }
        if let Some(id) = self.domain_id {
            let domain = crate::domains::selected(app, id).await?;
            if (self.url_kind == "short" && domain.kind != "short")
                || (self.url_kind == "direct" && domain.kind != "image")
                || self.url_kind == "viewer"
            {
                return Err(Error::bad("Choose an image domain for direct links or a short-link domain for short links. Viewer pages use the primary application."));
            }
        }
        if !["direct", "viewer", "short"].contains(&self.url_kind.as_str())
            || self.rules.len() > 20
            || self.metadata.len() > 10
            || self.metadata.iter().any(|(k, v)| {
                k.is_empty()
                    || k.len() > 40
                    || v.len() > 256
                    || k.chars().any(char::is_control)
                    || v.chars().any(char::is_control)
            })
        {
            return Err(Error::bad("Invalid profile link or metadata settings."));
        }
        for rule in &self.rules {
            if !["mime", "filename", "metadata"].contains(&rule.kind.as_str())
                || rule.pattern.is_empty()
                || rule.pattern.len() > 120
                || (rule.kind == "metadata" && (rule.key.is_empty() || rule.key.len() > 40))
            {
                return Err(Error::bad("Routing rules need a MIME type, filename or explicit metadata field and a pattern of up to 120 characters."));
            }
            media::folder_owned(app, owner, rule.folder_id).await?;
            crate::uploads::path_parts(&date_path(&rule.subpath))?;
        }
        Ok(())
    }
}
fn date_path(raw: &str) -> String {
    let now = chrono::Utc::now();
    let mut path = raw.to_owned();
    for (key, format) in [
        ("{year}", "%Y"),
        ("{month}", "%m"),
        ("{month_name}", "%B"),
        ("{day}", "%d"),
    ] {
        path = path.replace(key, &now.format(format).to_string());
    }
    path
}
/// Only the authenticated profile-upload path may override inherited expiry.
/// A skipped duplicate would return an unrelated entry with a different lifetime.
pub fn apply_profile_expiry(
    options: &mut Options,
    source: &str,
    profile: Option<Uuid>,
    hours: Option<i32>,
) {
    if source == "ShareX" && profile.is_some() {
        if let Some(hours) = hours {
            options.expires_hours = Some(hours);
            if options.duplicates == "skip" {
                options.duplicates = "keep".into();
            }
        }
    }
}
// Bounded wildcard matching; patterns contain only literal characters, * and ?.
fn matches(pattern: &str, value: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let value: Vec<char> = value.to_lowercase().chars().collect();
    let mut prior = vec![false; value.len() + 1];
    prior[0] = true;
    for p in pattern {
        let mut next = vec![false; value.len() + 1];
        if p == '*' {
            next[0] = prior[0];
        }
        for j in 1..=value.len() {
            next[j] = if p == '*' {
                prior[j] || next[j - 1]
            } else {
                prior[j - 1] && (p == '?' || p == value[j - 1])
            };
        }
        prior = next;
    }
    prior[value.len()]
}
pub async fn route(
    app: &App,
    profile: &Profile,
    filename: &str,
    input: &std::path::Path,
    metadata: &BTreeMap<String, String>,
    options: &mut Options,
) -> Result<ProfileOptions> {
    use tokio::io::AsyncReadExt;
    let extras: ProfileOptions =
        serde_json::from_value(profile.options.clone()).map_err(Error::internal)?;
    let mut file = tokio::fs::File::open(input).await?;
    let mut signature = [0u8; 64];
    let n = file.read(&mut signature).await?;
    let mime = if signature.get(4..8) == Some(b"ftyp") && n >= 12 {
        "video/mp4"
    } else {
        image::guess_format(&signature[..n])
            .map(|f| f.to_mime_type())
            .unwrap_or("application/octet-stream")
    };
    for rule in &extras.rules {
        if rule.kind == "metadata" && !metadata.contains_key(&rule.key) {
            continue;
        }
        let value = match rule.kind.as_str() {
            "mime" => mime,
            "filename" => filename,
            _ => metadata.get(&rule.key).map(|s| s.as_str()).unwrap_or(""),
        };
        if matches(&rule.pattern, value) {
            options.folder = crate::uploads::route_path(
                app,
                profile.owner_id,
                rule.folder_id,
                &date_path(&rule.subpath),
            )
            .await?;
            break;
        }
    }
    let mut dated = profile.clone();
    dated.folder_id = options.folder;
    options.folder = crate::organization::route_folder(app, &dated).await?;
    Ok(extras)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expiry_is_scoped_to_authenticated_profile_uploads() {
        let profile = Some(Uuid::new_v4());
        for (source, profile, hours, expected) in [
            ("ShareX", profile, Some(168), Some(168)),
            ("ShareX", None, Some(168), Some(24)),
            ("Web", profile, Some(168), Some(24)),
            ("API", None, Some(168), Some(24)),
            ("ShareX", profile, None, Some(24)),
        ] {
            let mut options = Options::default();
            options.expires_hours = Some(24);
            options.duplicates = "skip".into();
            apply_profile_expiry(&mut options, source, profile, hours);
            assert_eq!(options.expires_hours, expected);
            assert_eq!(
                options.duplicates,
                if expected == Some(168) {
                    "keep"
                } else {
                    "skip"
                }
            );
        }
        let mut options = Options::default();
        options.duplicates = "reject".into();
        apply_profile_expiry(&mut options, "ShareX", profile, Some(168));
        assert_eq!(options.duplicates, "reject");
    }
    #[test]
    fn wildcard_routing() {
        assert!(matches("Screenshot-*.png", "screenshot-2026.png"));
        assert!(matches("image/*", "image/gif"));
        assert!(!matches("image/gif", "image/png"));
        assert!(matches("project-?", "project-A"));
        assert!(!matches("project-?", "project-ab"));
    }
}
