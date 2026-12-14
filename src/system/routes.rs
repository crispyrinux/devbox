use axum::extract::{Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::jobs::repo::count_active_jobs;
use crate::state::AppState;
use crate::system::cli_paths::{delete_override, set_override};
use crate::system::preferences::{
    get_preferences, save_preferences, AppPreferences, UpdatePreferencesRequest,
};
use crate::system::probe::{probe_all_clis, CliProbeResult};
use crate::temp_manager::{CleanupReport, TempStats};
use crate::tools::discovery_inbox::repo::count_total_items;

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub version: &'static str,
    pub bind: String,
}

#[derive(Serialize)]
pub struct SystemStatusResponse {
    pub bind: String,
    pub cli_tools: Vec<CliProbeResult>,
    pub temp: TempStats,
    pub inbox_count: i64,
    pub active_jobs_count: i64,
    pub preferences: AppPreferences,
}

#[derive(Deserialize)]
pub struct CleanupQuery {
    #[serde(default)]
    pub force: bool,
}

#[derive(Deserialize)]
pub struct UpdateCliPathRequest {
    pub tool_key: String,
    #[serde(default)]
    pub custom_path: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/system/status", get(system_status))
        .route("/system/cli-paths", put(update_cli_path))
        .route(
            "/system/preferences",
            get(fetch_preferences).put(update_preferences),
        )
        .route("/system/temp/cleanup", post(cleanup_temp))
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        bind: state.config.bind_addr(),
    })
}

async fn system_status(
    State(state): State<AppState>,
) -> Result<Json<SystemStatusResponse>, AppError> {
    let (cli_tools, temp, inbox_count, active_jobs_count, preferences) = tokio::try_join!(
        async { Ok::<_, AppError>(probe_all_clis(&state.db).await) },
        state.temp.stats(),
        count_total_items(&state.db),
        count_active_jobs(&state.db),
        get_preferences(&state.db),
    )?;

    Ok(Json(SystemStatusResponse {
        bind: state.config.bind_addr(),
        cli_tools,
        temp,
        inbox_count,
        active_jobs_count,
        preferences,
    }))
}

async fn fetch_preferences(
    State(state): State<AppState>,
) -> Result<Json<AppPreferences>, AppError> {
    Ok(Json(get_preferences(&state.db).await?))
}

async fn update_preferences(
    State(state): State<AppState>,
    Json(payload): Json<UpdatePreferencesRequest>,
) -> Result<Json<AppPreferences>, AppError> {
    let updated = save_preferences(&state.db, &payload).await?;
    Ok(Json(updated))
}

async fn update_cli_path(
    State(state): State<AppState>,
    Json(payload): Json<UpdateCliPathRequest>,
) -> Result<Json<Vec<CliProbeResult>>, AppError> {
    let trimmed = payload
        .custom_path
        .as_deref()
        .map(str::trim)
        .unwrap_or_default();

    if trimmed.is_empty() {
        delete_override(&state.db, &payload.tool_key).await?;
    } else {
        set_override(&state.db, &payload.tool_key, trimmed).await?;
    }

    Ok(Json(probe_all_clis(&state.db).await))
}

async fn cleanup_temp(
    State(state): State<AppState>,
    Query(query): Query<CleanupQuery>,
) -> Result<Json<CleanupReport>, AppError> {
    let report = state.temp.cleanup(query.force).await?;
    Ok(Json(report))
}
