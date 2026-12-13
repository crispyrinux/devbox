pub mod agy_cli;
pub mod openai_compat;
pub mod repo;
pub mod routes;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::AppError;

pub const DEFAULT_PROVIDER_PRESET: &str = "gemini";
pub const DEFAULT_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai";
pub const DEFAULT_MODEL: &str = "gemini-2.5-flash";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiBackendKind {
    None,
    OpenaiCompat,
    AgyCli,
}

impl AiBackendKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::OpenaiCompat => "openai_compat",
            Self::AgyCli => "agy_cli",
        }
    }

    pub fn from_db_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" => Ok(Self::None),
            "openai_compat" => Ok(Self::OpenaiCompat),
            "agy_cli" => Ok(Self::AgyCli),
            other => Err(AppError::Internal(format!(
                "unknown AI backend kind '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AiSettingsRow {
    pub active_backend: AiBackendKind,
    pub provider_preset: String,
    pub base_url: String,
    pub model: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiSettingsResponse {
    pub active_backend: AiBackendKind,
    pub provider_preset: String,
    pub base_url: String,
    pub model: String,
    pub has_key: bool,
    pub key_preview: Option<String>,
    pub agy_available: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiRole {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiMessage {
    pub role: AiRole,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct AiRequest {
    pub messages: Vec<AiMessage>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiResponse {
    pub provider: String,
    pub model: String,
    pub content: String,
    pub latency_ms: u64,
}

pub enum AiProvider {
    OpenAiCompat(openai_compat::OpenAiConfig),
    AgyCli(agy_cli::AgyCliConfig),
}

impl AiProvider {
    pub async fn complete(
        &self,
        http: &reqwest::Client,
        req: &AiRequest,
    ) -> Result<AiResponse, AppError> {
        match self {
            Self::OpenAiCompat(cfg) => openai_compat::complete_chat(http, cfg, req).await,
            Self::AgyCli(cfg) => agy_cli::run_headless_prompt(cfg, req).await,
        }
    }
}

pub fn validate_base_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("base_url cannot be empty".to_string()));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|err| AppError::Validation(format!("invalid base_url: {err}")))?;

    let host = parsed
        .host_str()
        .ok_or_else(|| AppError::Validation("base_url must include a host".to_string()))?;

    let is_loopback = is_loopback_host(host);
    match parsed.scheme() {
        "https" => {}
        "http" if is_loopback => {}
        "http" => {
            return Err(AppError::Validation(
                "http:// base_url is only allowed for localhost / 127.0.0.1; use https:// for remote providers".to_string(),
            ));
        }
        other => {
            return Err(AppError::Validation(format!(
                "unsupported URL scheme '{other}'; expected https or loopback http"
            )));
        }
    }

    Ok(trimmed.trim_end_matches('/').to_string())
}

pub fn is_loopback_base_url(base_url: &str) -> bool {
    Url::parse(base_url)
        .ok()
        .and_then(|u| u.host_str().map(is_loopback_host))
        .unwrap_or(false)
}

fn is_loopback_host(host: &str) -> bool {
    matches!(
        host.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "::1" | "[::1]"
    )
}

pub fn validate_model_name(raw: &str, required: bool) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        if required {
            return Err(AppError::Validation(
                "model name cannot be empty".to_string(),
            ));
        }
        return Ok(String::new());
    }
    if trimmed.len() > 128 || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AppError::Validation(
            "model name must be <= 128 chars with no whitespace or control characters".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_provider_preset(raw: &str) -> Result<String, AppError> {
    let normalized = raw.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "gemini" | "openrouter" | "ollama" | "custom" => Ok(normalized),
        other => Err(AppError::Validation(format!(
            "unsupported provider_preset '{other}'; expected gemini, openrouter, ollama, or custom"
        ))),
    }
}
