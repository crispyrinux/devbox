use std::convert::Infallible;

use axum::extract::{Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use tokio::sync::broadcast::error::RecvError;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

use crate::error::AppError;
use crate::state::AppState;

use super::model::{ClearHistoryResponse, CreateDemoJobRequest, JobRecord, JobStatus};
use super::repo;

#[derive(Debug, Deserialize)]
pub struct ListJobsQuery {
    pub limit: Option<i64>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DownloadJobQuery {
    pub inline: Option<bool>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/jobs", get(list_jobs))
        .route("/jobs/demo", post(create_demo_job))
        .route("/jobs/history", delete(clear_history))
        .route("/jobs/{id}", get(get_job_by_id))
        .route("/jobs/{id}/events", get(job_events_sse))
        .route("/jobs/{id}/cancel", post(cancel_job))
        .route("/jobs/{id}/download", get(download_job_output))
}

async fn list_jobs(
    State(state): State<AppState>,
    Query(query): Query<ListJobsQuery>,
) -> Result<Json<Vec<JobRecord>>, AppError> {
    let limit = query.limit.unwrap_or(50);
    let status_filter = match query.status.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() && !raw.eq_ignore_ascii_case("all") => {
            Some(JobStatus::from_filter_str(raw)?)
        }
        _ => None,
    };

    let jobs = repo::list_recent_jobs(&state.db, limit, status_filter).await?;
    Ok(Json(jobs))
}

async fn create_demo_job(
    State(state): State<AppState>,
    Json(payload): Json<CreateDemoJobRequest>,
) -> Result<Json<JobRecord>, AppError> {
    let record = state.jobs.submit_demo_job(payload).await?;
    Ok(Json(record))
}

async fn clear_history(
    State(state): State<AppState>,
) -> Result<Json<ClearHistoryResponse>, AppError> {
    let removed = repo::clear_terminal_jobs(&state.db).await?;
    Ok(Json(ClearHistoryResponse { removed }))
}

async fn get_job_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<JobRecord>, AppError> {
    let parsed = Uuid::parse_str(id.trim())
        .map_err(|_| AppError::Validation("invalid job id UUID".to_string()))?;
    let job = repo::get_job(&state.db, &parsed.to_string())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("job '{parsed}' not found")))?;

    Ok(Json(job))
}

async fn job_events_sse(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>>, AppError> {
    let (snapshot, maybe_rx) = state.jobs.subscribe(&id).await?;
    let (stream_tx, stream_rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(32);

    tokio::spawn(async move {
        let initial_terminal = snapshot.status.is_terminal();
        let initial_evt = record_to_sse_event(&snapshot);
        if stream_tx.send(Ok(initial_evt)).await.is_err() || initial_terminal {
            return;
        }

        let Some(mut rx) = maybe_rx else {
            return;
        };

        loop {
            match rx.recv().await {
                Ok(evt) => {
                    let done = evt.job.status.is_terminal();
                    let sse_evt = record_to_sse_event(&evt.job);
                    if stream_tx.send(Ok(sse_evt)).await.is_err() || done {
                        break;
                    }
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            }
        }
    });

    Ok(Sse::new(ReceiverStream::new(stream_rx)).keep_alive(KeepAlive::default()))
}

async fn cancel_job(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<JobRecord>, AppError> {
    let record = state.jobs.cancel(&id).await?;
    Ok(Json(record))
}

async fn download_job_output(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<DownloadJobQuery>,
) -> Result<impl IntoResponse, AppError> {
    let (path, filename, mime) = state.jobs.resolve_download(&id).await?;
    let bytes = tokio::fs::read(&path).await?;

    let content_type = HeaderValue::from_str(&mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition_kind = if query.inline.unwrap_or(false)
        && (mime == "application/pdf" || mime.starts_with("image/"))
    {
        "inline"
    } else {
        "attachment"
    };
    let disposition_str = format!("{disposition_kind}; filename=\"{filename}\"");
    let content_disposition = HeaderValue::from_str(&disposition_str)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));

    Ok((
        StatusCode::OK,
        [
            (CONTENT_TYPE, content_type),
            (CONTENT_DISPOSITION, content_disposition),
            (CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    ))
}

fn record_to_sse_event(record: &JobRecord) -> Event {
    let json = serde_json::to_string(record).unwrap_or_else(|_| "{}".to_string());
    Event::default()
        .event("progress")
        .id(record.id.clone())
        .data(json)
}
