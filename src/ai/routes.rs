use axum::extract::State;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::secrets::mask_api_key;
use crate::state::AppState;

use super::agy_cli::{is_agy_available, AgyCliConfig};
use super::openai_compat::OpenAiConfig;
use super::{
    is_loopback_base_url, repo, validate_base_url, validate_model_name, validate_provider_preset,
    AiBackendKind, AiMessage, AiProvider, AiRequest, AiRole, AiSettingsResponse, AiSettingsRow,
};

#[derive(Debug, Deserialize)]
pub struct UpdateAiSettingsRequest {
    pub active_backend: AiBackendKind,
    pub provider_preset: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TestAiRequest {
    pub prompt: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TestAiResponse {
    pub ok: bool,
    pub provider: String,
    pub model: String,
    pub reply: String,
    pub latency_ms: u64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/settings/ai", get(get_ai_settings).put(update_ai_settings))
        .route("/settings/ai/key", delete(delete_ai_key))
        .route("/settings/ai/test", post(test_ai_connection))
}

async fn get_ai_settings(
    State(state): State<AppState>,
) -> Result<Json<AiSettingsResponse>, AppError> {
    let (row, secret, agy_available) = tokio::join!(
        repo::get_settings(&state.db),
        state.secrets.get_secret(),
        is_agy_available("agy")
    );
    let row = row?;
    let secret = secret?;

    Ok(Json(build_response(row, secret.as_deref(), agy_available)))
}

async fn update_ai_settings(
    State(state): State<AppState>,
    Json(payload): Json<UpdateAiSettingsRequest>,
) -> Result<Json<AiSettingsResponse>, AppError> {
    let current = repo::get_settings(&state.db).await?;

    let provider_preset = match payload.provider_preset.as_deref() {
        Some(raw) => validate_provider_preset(raw)?,
        None => current.provider_preset,
    };

    let base_url = match payload.base_url.as_deref() {
        Some(raw) => validate_base_url(raw)?,
        None => current.base_url,
    };

    let model_required = payload.active_backend == AiBackendKind::OpenaiCompat;
    let model = match payload.model.as_deref() {
        Some(raw) => validate_model_name(raw, model_required)?,
        None => {
            if model_required && current.model.trim().is_empty() {
                return Err(AppError::Validation(
                    "model is required for OpenAI-compatible backend".to_string(),
                ));
            }
            current.model
        }
    };

    if let Some(raw_key) = payload.api_key.as_deref() {
        if !raw_key.trim().is_empty() {
            state.secrets.set_secret(raw_key).await?;
        }
    }

    let next_row = AiSettingsRow {
        active_backend: payload.active_backend,
        provider_preset,
        base_url,
        model,
        updated_at: current.updated_at,
    };

    let saved = repo::upsert_settings(&state.db, &next_row).await?;
    let (secret, agy_available) = tokio::join!(state.secrets.get_secret(), is_agy_available("agy"));
    let secret = secret?;

    Ok(Json(build_response(
        saved,
        secret.as_deref(),
        agy_available,
    )))
}

async fn delete_ai_key(
    State(state): State<AppState>,
) -> Result<Json<AiSettingsResponse>, AppError> {
    state.secrets.delete_secret().await?;
    let (saved, agy_available) =
        tokio::join!(repo::get_settings(&state.db), is_agy_available("agy"));
    let saved = saved?;

    Ok(Json(build_response(saved, None, agy_available)))
}

async fn test_ai_connection(
    State(state): State<AppState>,
    Json(payload): Json<TestAiRequest>,
) -> Result<Json<TestAiResponse>, AppError> {
    let settings = repo::get_settings(&state.db).await?;
    let prompt_text = payload
        .prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Reply with OK.")
        .to_string();

    if prompt_text.len() > 2000 {
        return Err(AppError::Validation(
            "test prompt must be <= 2000 characters".to_string(),
        ));
    }

    let provider = match settings.active_backend {
        AiBackendKind::None => {
            return Err(AppError::Validation(
                "AI backend is currently Disabled. Choose OpenAI-Compatible API or Antigravity CLI and save settings first.".to_string(),
            ));
        }
        AiBackendKind::OpenaiCompat => {
            let api_key = state.secrets.get_secret().await?;
            let is_local = is_loopback_base_url(&settings.base_url);
            if api_key.is_none() && !is_local {
                return Err(AppError::Validation(
                    "Save an API key in Windows Credential Manager before testing a remote OpenAI-compatible provider.".to_string(),
                ));
            }
            AiProvider::OpenAiCompat(OpenAiConfig {
                base_url: settings.base_url.clone(),
                model: settings.model.clone(),
                api_key,
            })
        }
        AiBackendKind::AgyCli => {
            let model = if settings.model.trim().is_empty() {
                None
            } else {
                Some(settings.model.clone())
            };
            AiProvider::AgyCli(AgyCliConfig {
                binary: "agy".to_string(),
                model,
                timeout_secs: 45,
            })
        }
    };

    let req = AiRequest {
        messages: vec![AiMessage {
            role: AiRole::User,
            content: prompt_text,
        }],
        max_tokens: Some(128),
        temperature: Some(0.1),
    };

    let res = provider.complete(&state.http, &req).await?;

    Ok(Json(TestAiResponse {
        ok: true,
        provider: res.provider,
        model: res.model,
        reply: res.content,
        latency_ms: res.latency_ms,
    }))
}

fn build_response(
    row: AiSettingsRow,
    secret: Option<&str>,
    agy_available: bool,
) -> AiSettingsResponse {
    let has_key = secret.map(|s| !s.trim().is_empty()).unwrap_or(false);
    let key_preview = secret.filter(|s| !s.trim().is_empty()).map(mask_api_key);
    AiSettingsResponse {
        active_backend: row.active_backend,
        provider_preset: row.provider_preset,
        base_url: row.base_url,
        model: row.model,
        has_key,
        key_preview,
        agy_available,
        updated_at: row.updated_at,
    }
}
