use std::collections::HashSet;
use std::io::ErrorKind;
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::process::Command;
use url::Url;

use crate::ai::{self, AiMessage, AiProvider, AiRequest, AiRole};
use crate::error::AppError;

use super::github::{is_valid_github_segment, parse_github_url};
use super::model::ItemCategory;

pub const YT_DLP_INSTALL_HINT: &str = "winget install yt-dlp.yt-dlp";
pub const MAX_CAPTION_BYTES: usize = 16 * 1024;
const MAX_CANDIDATES: usize = 10;

const INSTAGRAM_HOSTS: &[&str] = &[
    "instagram.com",
    "www.instagram.com",
    "m.instagram.com",
    "instagr.am",
];

const TIKTOK_HOSTS: &[&str] = &[
    "tiktok.com",
    "www.tiktok.com",
    "m.tiktok.com",
    "vm.tiktok.com",
    "vt.tiktok.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocialPlatform {
    Instagram,
    TikTok,
}

impl SocialPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Instagram => "instagram",
            Self::TikTok => "tiktok",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct InboxMediaCapabilities {
    pub yt_dlp_available: bool,
    pub yt_dlp_version: Option<String>,
    pub ai_backend: String,
    pub install_hint: &'static str,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExtractMediaRequest {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub manual_caption: Option<String>,
    #[serde(default)]
    pub use_ai: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedCandidate {
    pub name: String,
    pub category: ItemCategory,
    pub suggested_url: Option<String>,
    pub tags: Vec<String>,
    pub source: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtractMediaResponse {
    pub platform: String,
    pub source_url: Option<String>,
    pub uploader: Option<String>,
    pub media_title: Option<String>,
    pub raw_caption: String,
    pub candidates: Vec<ExtractedCandidate>,
    pub ai_used: bool,
    pub ai_backend: String,
    pub ai_warning: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FetchedSocialMedia {
    pub platform: SocialPlatform,
    pub source_url: String,
    pub uploader: Option<String>,
    pub media_title: Option<String>,
    pub raw_caption: String,
}

#[derive(Debug, Deserialize)]
struct YtDlpMetadataPayload {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    uploader: Option<String>,
    #[serde(default)]
    channel: Option<String>,
    #[serde(default)]
    webpage_url: Option<String>,
}

pub fn validate_social_media_url(raw: &str) -> Result<(SocialPlatform, Url), AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "Instagram or TikTok URL cannot be empty.".to_string(),
        ));
    }
    if trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::Validation(
            "URL contains whitespace, control characters, or exceeds 2048 characters.".to_string(),
        ));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|_| AppError::Validation("Please enter a valid https URL.".to_string()))?;

    if parsed.scheme() != "https" {
        return Err(AppError::Validation(
            "Only https Instagram or TikTok URLs are allowed.".to_string(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() || parsed.port().is_some() {
        return Err(AppError::Validation(
            "Credentials and custom ports are not allowed in social media URLs.".to_string(),
        ));
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| AppError::Validation("URL must include a valid host.".to_string()))?
        .to_ascii_lowercase();

    if INSTAGRAM_HOSTS.contains(&host.as_str()) {
        return Ok((SocialPlatform::Instagram, parsed));
    }
    if TIKTOK_HOSTS.contains(&host.as_str()) {
        return Ok((SocialPlatform::TikTok, parsed));
    }

    Err(AppError::Validation(
        "Only Instagram (instagram.com, instagr.am) and TikTok (tiktok.com, vm.tiktok.com, vt.tiktok.com) URLs are supported.".to_string(),
    ))
}

pub fn build_yt_dlp_caption_args(url: &str) -> Vec<String> {
    vec![
        "--dump-json".to_string(),
        "--skip-download".to_string(),
        "--no-playlist".to_string(),
        "--no-warnings".to_string(),
        "--".to_string(),
        url.to_string(),
    ]
}

pub async fn probe_inbox_media_capabilities(db: &SqlitePool) -> InboxMediaCapabilities {
    let (yt_dlp_version, ai_res) = tokio::join!(probe_yt_dlp(), ai::repo::get_settings(db));
    let ai_backend = ai_res
        .map(|s| s.active_backend.as_str().to_string())
        .unwrap_or_else(|_| "none".to_string());

    InboxMediaCapabilities {
        yt_dlp_available: yt_dlp_version.is_some(),
        yt_dlp_version,
        ai_backend,
        install_hint: YT_DLP_INSTALL_HINT,
    }
}

async fn probe_yt_dlp() -> Option<String> {
    let fut = Command::new("yt-dlp")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();

    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(3), fut).await else {
        return None;
    };
    if !output.status.success() {
        return None;
    }

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn truncate_utf8_to_bytes(raw: &str, max_bytes: usize) -> String {
    if raw.len() <= max_bytes {
        return raw.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !raw.is_char_boundary(end) {
        end -= 1;
    }
    raw[..end].to_string()
}

pub async fn fetch_social_caption(
    platform: SocialPlatform,
    url: &Url,
) -> Result<FetchedSocialMedia, AppError> {
    let args = build_yt_dlp_caption_args(url.as_str());
    let fut = Command::new("yt-dlp")
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();

    let output = match tokio::time::timeout(Duration::from_secs(25), fut).await {
        Ok(Ok(out)) => out,
        Ok(Err(err)) if err.kind() == ErrorKind::NotFound => {
            return Err(AppError::External(format!(
                "yt-dlp is not installed on PATH. Install with: {YT_DLP_INSTALL_HINT} (or paste caption manually below)."
            )));
        }
        Ok(Err(err)) => {
            return Err(AppError::External(format!("failed to start yt-dlp: {err}")));
        }
        Err(_) => {
            return Err(AppError::External(
                "yt-dlp metadata extraction timed out after 25s (paste caption manually if the link requires login)."
                    .to_string(),
            ));
        }
    };

    if !output.status.success() {
        let stderr_snip: String = String::from_utf8_lossy(&output.stderr)
            .lines()
            .take(3)
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(AppError::External(format!(
            "yt-dlp could not read caption ({}): {}",
            output.status,
            if stderr_snip.is_empty() {
                "no stderr details (link may be private; paste caption manually)"
            } else {
                &stderr_snip
            }
        )));
    }

    let first_line = String::from_utf8_lossy(&output.stdout)
        .lines()
        .find(|l| !l.trim().is_empty())
        .ok_or_else(|| {
            AppError::External("yt-dlp returned empty JSON output for this URL.".to_string())
        })?
        .to_string();

    let meta: YtDlpMetadataPayload = serde_json::from_str(&first_line)
        .map_err(|err| AppError::External(format!("failed parsing yt-dlp metadata JSON: {err}")))?;

    let media_title = meta
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let uploader = meta
        .uploader
        .as_deref()
        .or(meta.channel.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let description = meta.description.as_deref().unwrap_or("").trim();
    let raw_caption = if !description.is_empty() {
        truncate_utf8_to_bytes(description, MAX_CAPTION_BYTES)
    } else if let Some(title) = media_title.as_deref() {
        truncate_utf8_to_bytes(title, MAX_CAPTION_BYTES)
    } else {
        return Err(AppError::External(
            "Post metadata contained no caption or title text. Paste the caption manually below."
                .to_string(),
        ));
    };

    let source_url = meta
        .webpage_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(url.as_str())
        .to_string();

    Ok(FetchedSocialMedia {
        platform,
        source_url,
        uploader,
        media_title,
        raw_caption,
    })
}

fn clean_token_edges(raw: &str) -> &str {
    raw.trim_matches(|c: char| {
        matches!(
            c,
            '(' | '['
                | '{'
                | '<'
                | '"'
                | '\''
                | ','
                | '.'
                | ';'
                | ':'
                | '!'
                | '?'
                | ')'
                | ']'
                | '}'
                | '>'
        )
    })
}

fn try_parse_github_candidate(token: &str, caption_lower: &str) -> Option<ExtractedCandidate> {
    let cleaned = clean_token_edges(token);
    if cleaned.is_empty() {
        return None;
    }

    let candidate_url = if cleaned.starts_with("https://") || cleaned.starts_with("http://") {
        cleaned.to_string()
    } else if cleaned.to_ascii_lowercase().starts_with("github.com/") {
        format!("https://{cleaned}")
    } else {
        return None;
    };

    let parsed = Url::parse(&candidate_url).ok()?;
    let target = parse_github_url(&parsed)?;

    let normalized_url = if parsed
        .host_str()?
        .eq_ignore_ascii_case("raw.githubusercontent.com")
        && parsed.path().to_ascii_lowercase().contains("skill.md")
    {
        parsed.as_str().to_string()
    } else {
        format!("https://github.com/{}/{}", target.owner, target.repo)
    };

    let looks_like_skill = target.looks_like_skill
        || caption_lower.contains("skill.md")
        || caption_lower.contains("claude skill")
        || caption_lower.contains("antigravity skill");

    let category = if looks_like_skill {
        ItemCategory::Skill
    } else {
        ItemCategory::Repo
    };

    let mut tags = vec!["github".to_string()];
    if category == ItemCategory::Skill {
        tags.push("skill".to_string());
    }

    Some(ExtractedCandidate {
        name: format!("{}/{}", target.owner, target.repo),
        category,
        suggested_url: Some(normalized_url),
        tags,
        source: "deterministic".to_string(),
        reason: "Direct GitHub reference found in caption.".to_string(),
    })
}

fn try_parse_owner_repo_pair(
    pair: &str,
    reason: &str,
    is_skill: bool,
) -> Option<ExtractedCandidate> {
    let cleaned = clean_token_edges(pair);
    let (owner, repo_raw) = cleaned.split_once('/')?;
    if owner.is_empty() || repo_raw.contains('/') {
        return None;
    }
    let repo = repo_raw.strip_suffix(".git").unwrap_or(repo_raw);
    if !is_valid_github_segment(owner) || !is_valid_github_segment(repo) {
        return None;
    }

    let category = if is_skill || repo.to_ascii_lowercase().contains("skill") {
        ItemCategory::Skill
    } else {
        ItemCategory::Repo
    };
    let mut tags = vec!["github".to_string()];
    if category == ItemCategory::Skill {
        tags.push("skill".to_string());
    }

    Some(ExtractedCandidate {
        name: format!("{owner}/{repo}"),
        category,
        suggested_url: Some(format!("https://github.com/{owner}/{repo}")),
        tags,
        source: "deterministic".to_string(),
        reason: reason.to_string(),
    })
}

pub fn extract_deterministic_candidates(caption: &str) -> Vec<ExtractedCandidate> {
    let caption_lower = caption.to_ascii_lowercase();
    let tokens: Vec<&str> = caption.split_whitespace().collect();
    let mut found: Vec<ExtractedCandidate> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();

    for (idx, tok) in tokens.iter().enumerate() {
        if let Some(cand) = try_parse_github_candidate(tok, &caption_lower) {
            push_unique_candidate(&mut found, &mut seen_keys, cand);
            continue;
        }

        // Handle "npx skills add owner/repo" or "skills add owner/repo"
        if tok.eq_ignore_ascii_case("add")
            && idx > 0
            && tokens[idx - 1].to_ascii_lowercase().contains("skill")
        {
            if let Some(next_tok) = tokens.get(idx + 1) {
                if let Some(cand) = try_parse_owner_repo_pair(
                    next_tok,
                    "Skill CLI install command found in caption.",
                    true,
                ) {
                    push_unique_candidate(&mut found, &mut seen_keys, cand);
                    continue;
                }
            }
        }

        // Handle explicit "github: owner/repo" or "repo: owner/repo"
        let lower_tok = tok.to_ascii_lowercase();
        if lower_tok == "github:" || lower_tok == "repo:" {
            if let Some(next_tok) = tokens.get(idx + 1) {
                if let Some(cand) = try_parse_owner_repo_pair(
                    next_tok,
                    "Explicit owner/repo notation found in caption.",
                    caption_lower.contains("skill"),
                ) {
                    push_unique_candidate(&mut found, &mut seen_keys, cand);
                }
            }
        }
    }

    found.truncate(MAX_CANDIDATES);
    found
}

fn candidate_dedup_key(cand: &ExtractedCandidate) -> String {
    if let Some(url) = cand.suggested_url.as_deref() {
        return format!(
            "url:{}",
            url.trim().trim_end_matches('/').to_ascii_lowercase()
        );
    }
    format!("name:{}", cand.name.trim().to_ascii_lowercase())
}

fn push_unique_candidate(
    list: &mut Vec<ExtractedCandidate>,
    seen: &mut HashSet<String>,
    cand: ExtractedCandidate,
) {
    if list.len() >= MAX_CANDIDATES {
        return;
    }
    let key = candidate_dedup_key(&cand);
    if seen.insert(key) {
        list.push(cand);
    }
}

#[derive(Debug, Deserialize)]
struct AiCandidateEnvelope {
    candidates: Vec<RawAiCandidate>,
}

#[derive(Debug, Deserialize)]
struct RawAiCandidate {
    name: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    suggested_url: Option<String>,
    #[serde(default)]
    tags: Option<Vec<String>>,
    #[serde(default)]
    reason: Option<String>,
}

fn strip_markdown_code_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let after_header = match rest.find('\n') {
            Some(pos) => &rest[pos + 1..],
            None => rest,
        };
        if let Some(end_fence) = after_header.rfind("```") {
            return after_header[..end_fence].trim();
        }
        return after_header.trim();
    }
    trimmed
}

fn sanitize_ai_url(raw: Option<String>) -> Option<String> {
    let text = raw?;
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    let scheme = parsed.scheme();
    if (scheme == "http" || scheme == "https") && parsed.host_str().is_some() {
        Some(parsed.to_string())
    } else {
        None
    }
}

fn normalize_ai_category(raw: Option<&str>) -> ItemCategory {
    match raw
        .map(str::trim)
        .unwrap_or("tool")
        .to_ascii_lowercase()
        .as_str()
    {
        "repo" => ItemCategory::Repo,
        "skill" => ItemCategory::Skill,
        "article" => ItemCategory::Article,
        "video" => ItemCategory::Video,
        _ => ItemCategory::Tool,
    }
}

pub fn parse_ai_candidates_json(raw: &str) -> Result<Vec<ExtractedCandidate>, AppError> {
    let stripped = strip_markdown_code_fences(raw);
    let raw_items: Vec<RawAiCandidate> =
        if let Ok(env) = serde_json::from_str::<AiCandidateEnvelope>(stripped) {
            env.candidates
        } else if let Ok(arr) = serde_json::from_str::<Vec<RawAiCandidate>>(stripped) {
            arr
        } else if let (Some(start), Some(end)) = (stripped.find('{'), stripped.rfind('}')) {
            let slice = &stripped[start..=end];
            serde_json::from_str::<AiCandidateEnvelope>(slice)
                .map(|e| e.candidates)
                .map_err(|err| {
                    AppError::External(format!("AI returned invalid candidate JSON: {err}"))
                })?
        } else {
            return Err(AppError::External(
                "AI response did not contain valid JSON candidates.".to_string(),
            ));
        };

    let mut out = Vec::new();
    for item in raw_items {
        let name = item.name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        let suggested_url = sanitize_ai_url(item.suggested_url);
        let tags: Vec<String> = item
            .tags
            .unwrap_or_default()
            .into_iter()
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .take(6)
            .collect();
        let reason = item
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .unwrap_or("Detected by AI from post caption.")
            .to_string();

        out.push(ExtractedCandidate {
            name,
            category: normalize_ai_category(item.category.as_deref()),
            suggested_url,
            tags,
            source: "ai".to_string(),
            reason,
        });
        if out.len() >= MAX_CANDIDATES {
            break;
        }
    }
    Ok(out)
}

pub fn merge_candidates(
    deterministic: Vec<ExtractedCandidate>,
    ai_items: Vec<ExtractedCandidate>,
) -> Vec<ExtractedCandidate> {
    let mut merged = Vec::with_capacity(deterministic.len() + ai_items.len());
    let mut seen = HashSet::new();

    for cand in deterministic {
        push_unique_candidate(&mut merged, &mut seen, cand);
    }
    for cand in ai_items {
        push_unique_candidate(&mut merged, &mut seen, cand);
    }
    merged
}

pub async fn extract_candidates_with_ai(
    http: &reqwest::Client,
    provider: &AiProvider,
    caption: &str,
    platform: &str,
) -> Result<Vec<ExtractedCandidate>, AppError> {
    let system_prompt = concat!(
        "You extract software repositories, AI skills, developer tools, or technical resources mentioned in social media captions.\n",
        "Return ONLY raw valid JSON matching this schema without markdown prose:\n",
        "{\"candidates\":[{\"name\":\"owner/repo or tool name\",\"category\":\"repo|skill|tool|article\",\"suggested_url\":\"https://... or null\",\"tags\":[\"tag1\"],\"reason\":\"short reason\"}]}\n",
        "Rules: Only include suggested_url if an explicit URL or clear GitHub owner/repo appears in the caption; otherwise set suggested_url to null. Never invent domains."
    );

    let user_prompt = format!(
        "Platform: {platform}\nExtract up to 5 candidate repositories, skills, or dev tools from this caption:\n\n{caption}"
    );

    let resp = provider
        .complete(
            http,
            &AiRequest {
                messages: vec![
                    AiMessage {
                        role: AiRole::System,
                        content: system_prompt.to_string(),
                    },
                    AiMessage {
                        role: AiRole::User,
                        content: user_prompt,
                    },
                ],
                max_tokens: Some(700),
                temperature: Some(0.1),
            },
        )
        .await?;

    parse_ai_candidates_json(&resp.content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn social_url_allowlist_accepts_ig_tiktok_and_rejects_other_hosts() {
        let (ig_plat, ig_url) =
            validate_social_media_url("https://www.instagram.com/reel/CxExample123/")
                .expect("valid ig");
        assert_eq!(ig_plat, SocialPlatform::Instagram);
        assert_eq!(ig_url.host_str(), Some("www.instagram.com"));

        let (tt_plat, _) =
            validate_social_media_url("https://vm.tiktok.com/ZM8example/").expect("valid tt");
        assert_eq!(tt_plat, SocialPlatform::TikTok);

        assert!(matches!(
            validate_social_media_url("http://www.instagram.com/reel/1"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            validate_social_media_url("https://youtube.com/watch?v=123"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            validate_social_media_url("https://user:pass@tiktok.com/@a/video/1"),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn yt_dlp_caption_args_use_double_dash_separator() {
        let args = build_yt_dlp_caption_args("https://www.tiktok.com/@dev/video/12345");
        assert_eq!(
            args,
            vec![
                "--dump-json",
                "--skip-download",
                "--no-playlist",
                "--no-warnings",
                "--",
                "https://www.tiktok.com/@dev/video/12345"
            ]
        );
    }

    #[test]
    fn deterministic_extractor_finds_github_urls_and_skill_repos() {
        let caption = "Check out https://github.com/tokio-rs/axum and install my Claude skill via npx skills add anthropics/skills or github: astral-sh/uv!";
        let cands = extract_deterministic_candidates(caption);

        assert_eq!(cands.len(), 3);
        assert_eq!(cands[0].name, "tokio-rs/axum");
        assert_eq!(cands[0].category, ItemCategory::Skill);
        assert_eq!(
            cands[0].suggested_url.as_deref(),
            Some("https://github.com/tokio-rs/axum")
        );
        assert_eq!(cands[1].name, "anthropics/skills");
        assert_eq!(
            cands[1].suggested_url.as_deref(),
            Some("https://github.com/anthropics/skills")
        );
        assert_eq!(cands[2].name, "astral-sh/uv");
    }

    #[test]
    fn ai_candidate_json_parser_handles_code_fences_and_filters_unsafe_urls() {
        let raw = r#"```json
{
  "candidates": [
    {
      "name": "astral-sh/uv",
      "category": "tool",
      "suggested_url": "https://github.com/astral-sh/uv",
      "tags": ["python", "package-manager"],
      "reason": "Fast Python package manager mentioned in reel."
    },
    {
      "name": "XSS Attempt",
      "category": "repo",
      "suggested_url": "javascript:alert(1)",
      "tags": [],
      "reason": "Malicious scheme"
    }
  ]
}
```"#;

        let parsed = parse_ai_candidates_json(raw).expect("parse fenced json");
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed[0].suggested_url.as_deref(),
            Some("https://github.com/astral-sh/uv")
        );
        assert_eq!(parsed[0].category, ItemCategory::Tool);
        assert_eq!(parsed[1].suggested_url, None);
    }
}
