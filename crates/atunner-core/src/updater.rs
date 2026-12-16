use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::config::AppSettings;
use crate::error::Result;
use crate::security::{
    validate_allowlisted_https_url, ATUNNER_RELEASES_API_URL, ATUNNER_RELEASES_URL,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub update_available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub release_notes: String,
}

impl Default for UpdateCheckResult {
    fn default() -> Self {
        Self {
            update_available: false,
            current_version: crate::APP_VERSION.to_string(),
            latest_version: crate::APP_VERSION.to_string(),
            release_url: ATUNNER_RELEASES_URL.to_string(),
            release_notes: String::new(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct GithubReleaseResponse {
    tag_name: Option<String>,
    html_url: Option<String>,
    body: Option<String>,
}

pub struct UpdateChecker {
    http: reqwest::Client,
}

impl UpdateChecker {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn check(&self, settings: &mut AppSettings) -> Result<UpdateCheckResult> {
        let mut res = UpdateCheckResult::default();
        if !settings.check_updates_on_startup {
            return Ok(res);
        }

        if let Ok(last) = DateTime::parse_from_rfc3339(&settings.last_update_check_utc) {
            let elapsed = Utc::now().signed_duration_since(last.with_timezone(&Utc));
            if elapsed.num_hours() < 24 {
                return Ok(res);
            }
        }

        let api_url = validate_allowlisted_https_url(ATUNNER_RELEASES_API_URL)?;
        let resp = self
            .http
            .get(api_url)
            .timeout(Duration::from_secs(6))
            .send()
            .await;

        settings.last_update_check_utc = Utc::now().to_rfc3339();

        let resp = match resp {
            Ok(r) => r,
            Err(e) => {
                warn!(error = %e, "GitHub update check request failed");
                return Ok(res);
            }
        };

        if !resp.status().is_success() {
            return Ok(res);
        }

        let data: GithubReleaseResponse = match resp.json().await {
            Ok(d) => d,
            Err(e) => {
                warn!(error = %e, "Failed to parse GitHub release JSON");
                return Ok(res);
            }
        };

        let tag = data
            .tag_name
            .unwrap_or_default()
            .trim_start_matches(['v', 'V'])
            .to_string();

        let html_url = data
            .html_url
            .filter(|u| validate_allowlisted_https_url(u).is_ok())
            .unwrap_or_else(|| ATUNNER_RELEASES_URL.to_string());

        if !tag.is_empty() && is_newer_version(&tag, crate::APP_VERSION) {
            res.update_available = true;
            res.latest_version = tag;
            res.release_url = html_url;
            res.release_notes = data.body.unwrap_or_default();
        }

        Ok(res)
    }
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Option<(u32, u32, u32)> {
        let core = s.trim_start_matches(['v', 'V']).split('-').next()?;
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u32>().ok()?;
        let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
        let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
        Some((major, minor, patch))
    };
    match (parse(latest), parse(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_cleanly() {
        assert!(is_newer_version("2.2.1", "2.2.0"));
        assert!(is_newer_version("v3.0.0", "2.2.0"));
        assert!(!is_newer_version("2.2.0", "2.2.0"));
        assert!(!is_newer_version("2.1.9", "2.2.0"));
        assert!(!is_newer_version("not-a-ver", "2.2.0"));
    }
}
