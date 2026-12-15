use std::convert::Infallible;

use axum::extract::{Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::error::RecvError;
use tokio_stream::wrappers::ReceiverStream;

use crate::error::AppError;
use crate::jobs::repo::count_active_jobs;
use crate::logs::{ClearLogsResponse, LogEntry, LogLevel, LogsResponse};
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

#[derive(Deserialize)]
pub struct LogsQuery {
    pub level: Option<String>,
    pub q: Option<String>,
    pub limit: Option<usize>,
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
        .route("/system/logs", get(list_logs).delete(clear_logs))
        .route("/system/logs/stream", get(stream_logs))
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

async fn list_logs(
    State(state): State<AppState>,
    Query(query): Query<LogsQuery>,
) -> Result<Json<LogsResponse>, AppError> {
    let level_filter = match query.level.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() && !raw.eq_ignore_ascii_case("all") => {
            Some(LogLevel::from_filter_str(raw).ok_or_else(|| {
                AppError::Validation(format!("unsupported log level filter '{raw}'"))
            })?)
        }
        _ => None,
    };

    let limit = query.limit.unwrap_or(300);
    Ok(Json(state.logs.list(
        level_filter,
        query.q.as_deref(),
        limit,
    )))
}

async fn clear_logs(State(state): State<AppState>) -> Json<ClearLogsResponse> {
    let cleared = state.logs.clear();
    Json(ClearLogsResponse { cleared })
}

async fn stream_logs(
    State(state): State<AppState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let mut rx = state.logs.subscribe();
    let (stream_tx, stream_rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(64);

    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(entry) => {
                    let evt = log_entry_to_sse_event(&entry);
                    if stream_tx.send(Ok(evt)).await.is_err() {
                        break;
                    }
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            }
        }
    });

    Sse::new(ReceiverStream::new(stream_rx)).keep_alive(KeepAlive::default())
}

fn log_entry_to_sse_event(entry: &LogEntry) -> Event {
    let json = serde_json::to_string(entry).unwrap_or_else(|_| "{}".to_string());
    Event::default()
        .event("log")
        .id(entry.seq.to_string())
        .data(json)
}
