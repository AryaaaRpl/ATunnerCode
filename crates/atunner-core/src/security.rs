use std::path::{Path, PathBuf};
use std::time::Duration;
use url::Url;

use crate::error::{AppError, Result};

pub const ALLOWED_HTTPS_HOSTS: &[&str] = &[
    "github.com",
    "api.github.com",
    "generativelanguage.googleapis.com",
    "www.techpowerup.com",
];

pub const THROTTLESTOP_OFFICIAL_URL: &str =
    "https://www.techpowerup.com/download/techpowerup-throttlestop/";
pub const RYZENADJ_RELEASES_URL: &str = "https://github.com/FlyGoat/RyzenAdj/releases";
pub const ATUNNER_RELEASES_URL: &str = "https://github.com/AryaaaRpl/ATunnerCode/releases";
pub const ATUNNER_RELEASES_API_URL: &str =
    "https://api.github.com/repos/AryaaaRpl/ATunnerCode/releases/latest";
pub const ATUNNER_RELEASES_LIST_API_URL: &str =
    "https://api.github.com/repos/AryaaaRpl/ATunnerCode/releases?per_page=10";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfficialUrl {
    ThrottleStopDownload,
    RyzenAdjReleases,
    AtunnerReleases,
}

impl OfficialUrl {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ThrottleStopDownload => THROTTLESTOP_OFFICIAL_URL,
            Self::RyzenAdjReleases => RYZENADJ_RELEASES_URL,
            Self::AtunnerReleases => ATUNNER_RELEASES_URL,
        }
    }
}

/// Strictly validates that `raw` is an `https://` URL whose exact host is in `ALLOWED_HTTPS_HOSTS`
/// and contains no embedded credentials or shell control characters.
pub fn validate_allowlisted_https_url(raw: &str) -> Result<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Security("URL cannot be empty".into()));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::Security(
            "URL contains forbidden control characters".into(),
        ));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|e| AppError::Security(format!("Invalid URL '{}': {}", trimmed, e)))?;

    if parsed.scheme() != "https" {
        return Err(AppError::Security(format!(
            "Only https:// URLs are permitted (got '{}')",
            parsed.scheme()
        )));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::Security(
            "URLs with embedded credentials are not permitted".into(),
        ));
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| AppError::Security("URL is missing a host".into()))?;

    let allowed = ALLOWED_HTTPS_HOSTS
        .iter()
        .any(|allowed_host| host.eq_ignore_ascii_case(allowed_host));

    if !allowed {
        return Err(AppError::Security(format!(
            "Host '{}' is not on the ATunnerCode HTTPS allowlist",
            host
        )));
    }

    Ok(parsed)
}

/// Validates an external `.exe` path before spawning (no relative paths, no UNC `\\...`,
/// no shell wrappers like `cmd.exe`/`powershell.exe`, must be a regular `.exe` file).
pub fn validate_external_exe_path(path: &Path, expected_file_name: Option<&str>) -> Result<PathBuf> {
    let raw = path.to_string_lossy();
    if raw.trim().is_empty() {
        return Err(AppError::Security("External executable path is empty".into()));
    }
    if raw.starts_with(r"\\") || raw.starts_with("//") {
        return Err(AppError::Security(
            "UNC network paths are rejected for external tools".into(),
        ));
    }
    if !path.is_absolute() {
        return Err(AppError::Security(
            "External executable path must be absolute".into(),
        ));
    }

    let ext_ok = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !ext_ok {
        return Err(AppError::Security(
            "External tool path must end with .exe".into(),
        ));
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::Security("Missing executable filename".into()))?;

    let forbidden_shells = ["cmd.exe", "powershell.exe", "pwsh.exe", "wscript.exe", "cscript.exe"];
    if forbidden_shells
        .iter()
        .any(|s| file_name.eq_ignore_ascii_case(s))
    {
        return Err(AppError::Security(format!(
            "Shell wrapper '{}' is forbidden as an external tool",
            file_name
        )));
    }

    if let Some(expected) = expected_file_name {
        if !file_name.eq_ignore_ascii_case(expected) {
            return Err(AppError::Security(format!(
                "Expected executable '{}', got '{}'",
                expected, file_name
            )));
        }
    }

    let canonical = std::fs::canonicalize(path).map_err(|e| {
        AppError::Security(format!(
            "Cannot canonicalize external tool '{}': {}",
            path.display(),
            e
        ))
    })?;

    let meta = std::fs::metadata(&canonical).map_err(|e| {
        AppError::Security(format!(
            "Cannot inspect external tool '{}': {}",
            canonical.display(),
            e
        ))
    })?;
    if !meta.is_file() {
        return Err(AppError::Security(format!(
            "External tool path '{}' is not a regular file",
            canonical.display()
        )));
    }

    // Strip Windows verbatim prefix `\\?\` when passing to Win32 APIs/GUI display, while keeping non-UNC check.
    let canonical_str = canonical.to_string_lossy();
    if let Some(stripped) = canonical_str.strip_prefix(r"\\?\UNC\") {
        return Err(AppError::Security(format!(
            "Canonicalized UNC path '\\\\{}' is rejected",
            stripped
        )));
    }
    if let Some(stripped) = canonical_str.strip_prefix(r"\\?\") {
        return Ok(PathBuf::from(stripped));
    }

    Ok(canonical)
}

/// Validates argv items passed to `ExternalToolRunner` (no NUL or CR/LF control characters).
pub fn validate_external_args(args: &[String]) -> Result<()> {
    for arg in args {
        if arg.contains('\0') || arg.contains('\r') || arg.contains('\n') {
            return Err(AppError::Security(
                "External tool argument contains forbidden control characters".into(),
            ));
        }
    }
    Ok(())
}

/// Builds the single shared HTTPS client with rustls, TLS 1.2+, and unified User-Agent.
pub fn build_shared_http_client() -> Result<reqwest::Client> {
    let user_agent = format!("ATunnerCode/{}", crate::APP_VERSION);
    reqwest::Client::builder()
        .user_agent(user_agent)
        .https_only(true)
        .min_tls_version(reqwest::tls::Version::TLS_1_2)
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(8))
        .build()
        .map_err(AppError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_accepts_official_https_hosts() {
        assert!(validate_allowlisted_https_url(THROTTLESTOP_OFFICIAL_URL).is_ok());
        assert!(validate_allowlisted_https_url(RYZENADJ_RELEASES_URL).is_ok());
        assert!(validate_allowlisted_https_url(ATUNNER_RELEASES_URL).is_ok());
        assert!(validate_allowlisted_https_url(ATUNNER_RELEASES_API_URL).is_ok());
        assert!(validate_allowlisted_https_url(ATUNNER_RELEASES_LIST_API_URL).is_ok());
        assert!(validate_allowlisted_https_url(
            "https://generativelanguage.googleapis.com/v1beta/interactions"
        )
        .is_ok());
    }

    #[test]
    fn allowlist_rejects_http_unlisted_and_tricks() {
        assert!(validate_allowlisted_https_url("http://github.com/AryaaaRpl/ATunnerCode").is_err());
        assert!(validate_allowlisted_https_url("https://evil.github.com/malware").is_err());
        assert!(validate_allowlisted_https_url("https://github.com.evil.com/x").is_err());
        assert!(validate_allowlisted_https_url("https://user:pass@github.com/x").is_err());
        assert!(validate_allowlisted_https_url("file:///C:/Windows/cmd.exe").is_err());
        assert!(validate_allowlisted_https_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn external_exe_path_rejects_relative_unc_and_shells() {
        assert!(validate_external_exe_path(Path::new("ryzenadj.exe"), Some("ryzenadj.exe")).is_err());
        assert!(
            validate_external_exe_path(Path::new(r"\\server\share\ryzenadj.exe"), Some("ryzenadj.exe"))
                .is_err()
        );
        assert!(
            validate_external_exe_path(Path::new(r"C:\Windows\System32\cmd.exe"), None).is_err()
        );
        assert!(
            validate_external_exe_path(Path::new(r"C:\tools\ryzenadj.bat"), None).is_err()
        );
    }
}
