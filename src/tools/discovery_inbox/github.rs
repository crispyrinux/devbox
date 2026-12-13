use std::time::Duration;

use serde::Deserialize;
use url::Url;

use crate::error::AppError;

const RESERVED_GITHUB_PATHS: &[&str] = &[
    "about",
    "collections",
    "events",
    "explore",
    "features",
    "issues",
    "login",
    "marketplace",
    "new",
    "notifications",
    "orgs",
    "pricing",
    "pulls",
    "search",
    "settings",
    "signup",
    "sponsors",
    "topics",
    "trending",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubTarget {
    pub owner: String,
    pub repo: String,
    pub looks_like_skill: bool,
}

#[derive(Debug, Clone)]
pub struct GitHubMetadata {
    pub full_name: String,
    pub description: String,
    pub language: Option<String>,
    pub stars: i64,
    pub topics: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubApiRepoResponse {
    full_name: String,
    description: Option<String>,
    language: Option<String>,
    stargazers_count: i64,
    #[serde(default)]
    topics: Vec<String>,
}

pub fn parse_github_url(url: &Url) -> Option<GitHubTarget> {
    let host = url.host_str()?.to_ascii_lowercase();
    if host != "github.com" && host != "www.github.com" && host != "raw.githubusercontent.com" {
        return None;
    }

    let segments: Vec<&str> = url
        .path_segments()?
        .filter(|segment| !segment.is_empty())
        .collect();

    if segments.len() < 2 {
        return None;
    }

    let owner = segments[0];
    let raw_repo = segments[1];
    let repo = raw_repo.strip_suffix(".git").unwrap_or(raw_repo);

    if !is_valid_github_segment(owner) || !is_valid_github_segment(repo) {
        return None;
    }

    if host != "raw.githubusercontent.com"
        && RESERVED_GITHUB_PATHS.contains(&owner.to_ascii_lowercase().as_str())
    {
        return None;
    }

    let path_lower = url.path().to_ascii_lowercase();
    let looks_like_skill =
        path_lower.contains("skill.md") || repo.to_ascii_lowercase().contains("skill");

    Some(GitHubTarget {
        owner: owner.to_string(),
        repo: repo.to_string(),
        looks_like_skill,
    })
}

pub(crate) fn is_valid_github_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && segment
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.')
}

// Allowlist outbound enrichment strictly to api.github.com to prevent SSRF on arbitrary URLs.
pub async fn fetch_repo_metadata(
    client: &reqwest::Client,
    owner: &str,
    repo: &str,
) -> Result<GitHubMetadata, AppError> {
    let mut api_url = Url::parse("https://api.github.com/repos")
        .map_err(|err| AppError::Internal(format!("invalid base GitHub API URL: {err}")))?;

    {
        let mut segments = api_url
            .path_segments_mut()
            .map_err(|()| AppError::Internal("GitHub API URL cannot be a base".to_string()))?;
        segments.push(owner);
        segments.push(repo);
    }

    let response = client
        .get(api_url)
        .timeout(Duration::from_secs(8))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "DevBox-Local/0.1")
        .send()
        .await
        .map_err(|err| AppError::External(format!("GitHub API request error: {err}")))?;

    let status = response.status();
    if !status.is_success() {
        return Err(AppError::External(format!(
            "GitHub API returned HTTP {}",
            status.as_u16()
        )));
    }

    let payload: GitHubApiRepoResponse = response
        .json()
        .await
        .map_err(|err| AppError::External(format!("Invalid GitHub API response: {err}")))?;

    Ok(GitHubMetadata {
        full_name: payload.full_name,
        description: payload.description.unwrap_or_default(),
        language: payload.language,
        stars: payload.stargazers_count,
        topics: payload.topics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_github_repo_and_strips_git_suffix() {
        let url = Url::parse("https://github.com/tokio-rs/axum.git").expect("valid url");
        let target = parse_github_url(&url).expect("github target");
        assert_eq!(target.owner, "tokio-rs");
        assert_eq!(target.repo, "axum");
        assert!(!target.looks_like_skill);
    }

    #[test]
    fn detects_skill_md_urls_and_raw_githubusercontent() {
        let url = Url::parse(
            "https://raw.githubusercontent.com/acme/agent-tools/main/skills/audit/SKILL.md",
        )
        .expect("valid url");
        let target = parse_github_url(&url).expect("github target");
        assert_eq!(target.owner, "acme");
        assert_eq!(target.repo, "agent-tools");
        assert!(target.looks_like_skill);
    }

    #[test]
    fn rejects_reserved_github_pages_and_non_github_hosts() {
        let reserved = Url::parse("https://github.com/explore/rust").expect("valid url");
        assert!(parse_github_url(&reserved).is_none());

        let other = Url::parse("https://example.com/tokio-rs/axum").expect("valid url");
        assert!(parse_github_url(&other).is_none());
    }
}
