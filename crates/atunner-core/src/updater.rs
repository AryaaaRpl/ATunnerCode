use std::cmp::Ordering;
use std::time::Duration;

use chrono::{DateTime, Utc};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::config::AppSettings;
use crate::error::Result;
use crate::security::{
    validate_allowlisted_https_url, ATUNNER_RELEASES_API_URL, ATUNNER_RELEASES_LIST_API_URL,
    ATUNNER_RELEASES_URL,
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

#[derive(Debug, Clone, Deserialize)]
struct GithubReleaseResponse {
    tag_name: Option<String>,
    html_url: Option<String>,
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

pub fn is_check_throttled(last_check_utc: &str, now: DateTime<Utc>) -> bool {
    let Ok(last) = DateTime::parse_from_rfc3339(last_check_utc) else {
        return false;
    };
    let elapsed = now.signed_duration_since(last.with_timezone(&Utc));
    elapsed.num_hours() >= 0 && elapsed.num_hours() < 24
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

        if is_check_throttled(&settings.last_update_check_utc, Utc::now()) {
            return Ok(res);
        }

        let latest_url = validate_allowlisted_https_url(ATUNNER_RELEASES_API_URL)?;
        let list_url = validate_allowlisted_https_url(ATUNNER_RELEASES_LIST_API_URL)?;

        let mut candidates: Vec<GithubReleaseResponse> = Vec::new();
        let mut parsed_any_2xx = false;
        let mut should_fetch_list = false;

        match self
            .http
            .get(latest_url)
            .timeout(Duration::from_secs(6))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                match resp.json::<GithubReleaseResponse>().await {
                    Ok(data) => {
                        parsed_any_2xx = true;
                        let latest_tag = normalized_tag(&data);
                        if !is_newer_version(&latest_tag, crate::APP_VERSION) {
                            should_fetch_list = true;
                        }
                        candidates.push(data);
                    }
                    Err(e) => {
                        warn!(error = %e, "Failed to parse GitHub latest release JSON");
                    }
                }
            }
            Ok(resp) if resp.status() == StatusCode::NOT_FOUND => {
                should_fetch_list = true;
            }
            Ok(resp) => {
                warn!(status = %resp.status(), "GitHub latest release check returned non-2xx");
            }
            Err(e) => {
                warn!(error = %e, "GitHub update check request failed");
                return Ok(res);
            }
        }

        if should_fetch_list {
            match self
                .http
                .get(list_url)
                .timeout(Duration::from_secs(6))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    match resp.json::<Vec<GithubReleaseResponse>>().await {
                        Ok(list) => {
                            parsed_any_2xx = true;
                            candidates.extend(list);
                        }
                        Err(e) => {
                            warn!(error = %e, "Failed to parse GitHub releases list JSON");
                        }
                    }
                }
                Ok(resp) => {
                    warn!(status = %resp.status(), "GitHub releases list returned non-2xx");
                }
                Err(e) => {
                    warn!(error = %e, "GitHub releases list request failed");
                }
            }
        }

        if parsed_any_2xx {
            settings.last_update_check_utc = Utc::now().to_rfc3339();
        }

        if let Some(best) = select_newest_release(&candidates, crate::APP_VERSION) {
            let tag = normalized_tag(best);
            let html_url = best
                .html_url
                .as_deref()
                .filter(|u| validate_allowlisted_https_url(u).is_ok())
                .map(str::to_string)
                .unwrap_or_else(|| ATUNNER_RELEASES_URL.to_string());

            res.update_available = true;
            res.latest_version = tag;
            res.release_url = html_url;
            res.release_notes = best.body.clone().unwrap_or_default();
        }

        Ok(res)
    }
}

fn normalized_tag(rel: &GithubReleaseResponse) -> String {
    rel.tag_name
        .as_deref()
        .unwrap_or_default()
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string()
}

fn select_newest_release<'a>(
    releases: &'a [GithubReleaseResponse],
    current: &str,
) -> Option<&'a GithubReleaseResponse> {
    let mut best: Option<(&'a GithubReleaseResponse, String)> = None;
    for rel in releases {
        if rel.draft {
            continue;
        }
        let tag = normalized_tag(rel);
        if tag.is_empty() || !is_newer_version(&tag, current) {
            continue;
        }
        let is_better = match &best {
            None => true,
            Some((prev_rel, prev_tag)) => {
                is_newer_version(&tag, prev_tag) || (tag == *prev_tag && !rel.prerelease && prev_rel.prerelease)
            }
        };
        if is_better {
            best = Some((rel, tag));
        }
    }
    best.map(|(r, _)| r)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreIdent {
    Num(u64),
    Text(String),
}

impl Ord for PreIdent {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            (Self::Num(_), Self::Text(_)) => Ordering::Less,
            (Self::Text(_), Self::Num(_)) => Ordering::Greater,
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreIdent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_pre_idents(raw: &str) -> Vec<PreIdent> {
    let mut out = Vec::new();
    for seg in raw.split(|c: char| c == '.' || c == '-' || c == '_' || c.is_whitespace()) {
        if seg.is_empty() {
            continue;
        }
        // Split mixed alphanumeric tokens like "alpha010" into ["alpha", "010"]
        let mut idx = 0;
        let bytes = seg.as_bytes();
        while idx < bytes.len() {
            let is_digit = bytes[idx].is_ascii_digit();
            let mut end = idx + 1;
            while end < bytes.len() && bytes[end].is_ascii_digit() == is_digit {
                end += 1;
            }
            let part = &seg[idx..end];
            if is_digit {
                if let Ok(n) = part.parse::<u64>() {
                    out.push(PreIdent::Num(n));
                }
            } else {
                out.push(PreIdent::Text(part.to_ascii_lowercase()));
            }
            idx = end;
        }
    }
    out
}

fn cmp_prerelease(a: &[PreIdent], b: &[PreIdent]) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            for (ia, ib) in a.iter().zip(b.iter()) {
                let ord = ia.cmp(ib);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            a.len().cmp(&b.len())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ParsedVersion {
    Semver {
        major: u32,
        minor: u32,
        patch: u32,
        pre: Vec<PreIdent>,
    },
    NamedPre(Vec<PreIdent>),
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (
                Self::Semver {
                    major: ma,
                    minor: mia,
                    patch: pa,
                    pre: prea,
                },
                Self::Semver {
                    major: mb,
                    minor: mib,
                    patch: pb,
                    pre: preb,
                },
            ) => (ma, mia, pa)
                .cmp(&(mb, mib, pb))
                .then_with(|| cmp_prerelease(prea, preb)),
            (Self::NamedPre(a), Self::NamedPre(b)) => cmp_prerelease(a, b),
            (Self::Semver { .. }, Self::NamedPre(_)) => Ordering::Greater,
            (Self::NamedPre(_), Self::Semver { .. }) => Ordering::Less,
        }
    }
}

impl PartialOrd for ParsedVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_version(s: &str) -> Option<ParsedVersion> {
    let trimmed = s.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let without_build = trimmed.split('+').next()?;
    if without_build.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        let (core, pre_raw) = match without_build.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (without_build, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u32>().ok()?;
        let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
        let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        let pre = pre_raw.map(parse_pre_idents).unwrap_or_default();
        return Some(ParsedVersion::Semver {
            major,
            minor,
            patch,
            pre,
        });
    }

    let idents = parse_pre_idents(without_build);
    if idents.iter().any(|i| matches!(i, PreIdent::Num(_))) {
        Some(ParsedVersion::NamedPre(idents))
    } else {
        None
    }
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;

    #[test]
    fn compares_semver_and_prereleases_cleanly() {
        assert!(is_newer_version("2.2.1", "2.2.0"));
        assert!(is_newer_version("v3.0.0", "2.2.0"));
        assert!(!is_newer_version("2.2.0", "2.2.0"));
        assert!(!is_newer_version("2.1.9", "2.2.0"));
        assert!(!is_newer_version("not-a-ver", "2.2.0"));

        // Pre-release ordering (SemVer 2.0.0)
        assert!(is_newer_version("2.2.0-alpha.10", "2.2.0-alpha.9"));
        assert!(is_newer_version("2.2.0-alpha.11", "2.2.0-alpha.10"));
        assert!(!is_newer_version("2.2.0-alpha.10", "2.2.0-alpha.10"));
        assert!(is_newer_version("2.2.0", "2.2.0-alpha.10"));
        assert!(!is_newer_version("2.2.0-alpha.10", "2.2.0"));
        assert!(is_newer_version("2.3.0-alpha.1", "2.2.0"));

        // Named pre-release tags like alpha-010 / alpha 010
        assert!(is_newer_version("alpha-010", "alpha-009"));
        assert!(is_newer_version("alpha 010", "alpha 009"));
        assert!(!is_newer_version("alpha-010", "alpha-010"));
        assert!(is_newer_version("alpha010", "alpha009"));
    }

    #[test]
    fn throttle_guards_24h_and_ignores_future_or_empty_timestamps() {
        let now = Utc::now();
        assert!(!is_check_throttled("", now));
        assert!(!is_check_throttled("invalid-ts", now));

        let recent = (now - ChronoDuration::hours(2)).to_rfc3339();
        assert!(is_check_throttled(&recent, now));

        let expired = (now - ChronoDuration::hours(25)).to_rfc3339();
        assert!(!is_check_throttled(&expired, now));

        // Clock moved backwards -> saved timestamp is in the future -> do not throttle forever
        let future = (now + ChronoDuration::hours(5)).to_rfc3339();
        assert!(!is_check_throttled(&future, now));
    }

    #[test]
    fn selects_highest_non_draft_release_including_prereleases() {
        let releases = vec![
            GithubReleaseResponse {
                tag_name: Some("v2.2.0-alpha.11".into()),
                html_url: Some("https://github.com/AryaaaRpl/ATunnerCode/releases/tag/v2.2.0-alpha.11".into()),
                body: Some("draft".into()),
                draft: true,
                prerelease: true,
            },
            GithubReleaseResponse {
                tag_name: Some("v2.2.0-alpha.9".into()),
                html_url: Some("https://github.com/AryaaaRpl/ATunnerCode/releases/tag/v2.2.0-alpha.9".into()),
                body: Some("older".into()),
                draft: false,
                prerelease: true,
            },
            GithubReleaseResponse {
                tag_name: Some("v2.2.0-alpha.10".into()),
                html_url: Some("https://github.com/AryaaaRpl/ATunnerCode/releases/tag/v2.2.0-alpha.10".into()),
                body: Some("alpha 10".into()),
                draft: false,
                prerelease: true,
            },
        ];

        let picked = select_newest_release(&releases, "2.2.0-alpha.8").unwrap();
        assert_eq!(picked.tag_name.as_deref(), Some("v2.2.0-alpha.10"));
    }
}
