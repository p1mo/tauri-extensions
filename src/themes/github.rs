//! Optional GitHub directory client for theme JSON files.
//!
//! URL construction is always available with the `themes` feature. HTTP
//! download requires `themes-github` and is not called by the unit tests.

#[cfg(feature = "themes-github")]
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, Result};

const API: &str = "https://api.github.com";

/// Unauthenticated GitHub contents client.
#[derive(Clone, Debug)]
pub struct GithubThemeSource {
    /// `owner/name`.
    pub repository: String,
    /// Directory inside the repository, without a leading slash.
    pub directory: String,
}

impl GithubThemeSource {
    /// Build a source after checking that `repository` is `owner/name`.
    pub fn new(repository: impl Into<String>, directory: impl Into<String>) -> Result<Self> {
        let repository = repository.into();
        let directory = directory.into().trim_matches('/').to_string();
        validate_repo(&repository)?;
        validate_directory(&directory)?;
        Ok(Self {
            repository,
            directory,
        })
    }

    /// Contents API URL for the configured directory.
    pub fn contents_url(&self) -> String {
        contents_url(&self.repository, &self.directory).expect("validated")
    }
}

/// `https://api.github.com/repos/{owner}/{name}/contents/{dir}`
pub fn contents_url(repository: &str, directory: &str) -> Result<String> {
    validate_repo(repository)?;
    let directory = directory.trim_matches('/');
    validate_directory(directory)?;
    if directory.is_empty() {
        Ok(format!("{API}/repos/{repository}/contents"))
    } else {
        Ok(format!("{API}/repos/{repository}/contents/{directory}"))
    }
}

/// Rate-limit endpoint used before a download.
pub fn rate_limit_url() -> &'static str {
    "https://api.github.com/rate_limit"
}

/// An empty directory means the repository root.
fn validate_directory(directory: &str) -> Result<()> {
    let bad_segment = |seg: &str| {
        seg.is_empty() || seg == "." || seg == ".." || seg.contains(['\\', '?', '#', '%'])
    };
    if !directory.is_empty() && directory.split('/').any(bad_segment) {
        return Err(Error::github("theme directory must be a relative path"));
    }
    Ok(())
}

fn validate_repo(repository: &str) -> Result<()> {
    let mut parts = repository.split('/');
    let owner = parts.next().unwrap_or("");
    let name = parts.next().unwrap_or("");
    let safe = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    };
    if parts.next().is_some() || !safe(owner) || !safe(name) {
        return Err(Error::github(
            "repository must look like owner/name using only letters, numbers, '.', '_' and '-'",
        ));
    }
    Ok(())
}

/// One entry from the GitHub contents API.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct GithubContent {
    /// File or directory name.
    pub name: String,
    /// `file` or `dir`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Download URL when `kind` is `file`.
    pub download_url: Option<String>,
}

/// Rate limit payload we care about.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct RateLimit {
    /// Requests remaining in the current window.
    pub remaining: u32,
    /// Unix timestamp when the window resets.
    pub reset: u64,
}

#[derive(Deserialize)]
struct RateLimitResponse {
    rate: RateLimit,
}

/// Parse a contents listing, keeping JSON files only.
pub fn parse_theme_listing(json: &str) -> Result<Vec<GithubContent>> {
    let items: Vec<GithubContent> = serde_json::from_str(json)?;
    Ok(items
        .into_iter()
        .filter(|item| item.kind == "file" && item.name.ends_with(".json"))
        .collect())
}

/// Parse the rate-limit response.
pub fn parse_rate_limit(json: &str) -> Result<RateLimit> {
    let parsed: RateLimitResponse = serde_json::from_str(json)?;
    Ok(parsed.rate)
}

#[cfg(feature = "themes-github")]
impl GithubThemeSource {
    /// List JSON theme files in the directory.
    pub fn list(&self) -> Result<Vec<GithubContent>> {
        let body = http_get(&self.contents_url())?;
        parse_theme_listing(&body)
    }

    /// Download JSON themes into `dest`. Returns the written paths.
    ///
    /// Refuses to start when the unauthenticated rate limit is already zero.
    pub fn download_into(&self, dest: impl AsRef<Path>) -> Result<Vec<PathBuf>> {
        let limit = parse_rate_limit(&http_get(rate_limit_url())?)?;
        if limit.remaining == 0 {
            return Err(Error::github(format!(
                "github rate limit exhausted until unix {}",
                limit.reset
            )));
        }
        let dest = dest.as_ref();
        std::fs::create_dir_all(dest)?;
        let mut written = Vec::new();
        for item in self.list()? {
            let Some(url) = item.download_url else {
                continue;
            };
            if !(url.starts_with("https://") && !url.contains("..")) {
                return Err(Error::github(format!("refusing download url {url}")));
            }
            // The name comes from the server: it must not leave `dest`.
            if item.name.contains(['/', '\\']) {
                return Err(Error::github(format!("refusing file name {}", item.name)));
            }
            let bytes = http_get(&url)?;
            let path = dest.join(&item.name);
            std::fs::write(&path, bytes)?;
            written.push(path);
        }
        Ok(written)
    }
}

#[cfg(feature = "themes-github")]
fn http_get(url: &str) -> Result<String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("tauri-extensions-theme-client")
        .build()
        .map_err(Error::github)?;
    let response = client.get(url).send().map_err(Error::github)?;
    let status = response.status();
    let body = response.text().map_err(Error::github)?;
    if !status.is_success() {
        return Err(Error::github(format!("HTTP {status}: {body}")));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_safe_urls() {
        let src = GithubThemeSource::new("oxide/themes", "/packs/dark").unwrap();
        assert_eq!(
            src.contents_url(),
            "https://api.github.com/repos/oxide/themes/contents/packs/dark"
        );
        assert!(GithubThemeSource::new("https://evil", "x").is_err());
        assert!(GithubThemeSource::new("ok/name", "../secrets").is_err());
        assert_eq!(rate_limit_url(), "https://api.github.com/rate_limit");
    }

    #[test]
    fn parses_listing_and_rate_limit() {
        let files = parse_theme_listing(
            r#"[{"name":"dark.json","type":"file","download_url":"https://example.com/dark.json"},{"name":"src","type":"dir","download_url":null}]"#,
        )
        .unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].name, "dark.json");
        let rate = parse_rate_limit(r#"{"rate":{"limit":60,"remaining":59,"reset":10}}"#).unwrap();
        assert_eq!(rate.remaining, 59);
    }
}
