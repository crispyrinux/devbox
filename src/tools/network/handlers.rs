use axum::extract::{Multipart, Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;

use crate::error::AppError;
use crate::state::AppState;

use super::lan_drop::{LanDropStatus, SharedDropFile, StartLanDropRequest};
use super::ports::{kill_process_sync, list_local_ports_sync, KillProcessResponse, PortEntry};

#[derive(Debug, Deserialize)]
pub struct PortsQuery {
    pub protocol: Option<String>,
    pub search: Option<String>,
}

pub async fn list_ports(Query(query): Query<PortsQuery>) -> Result<Json<Vec<PortEntry>>, AppError> {
    let entries = tokio::task::spawn_blocking(move || {
        list_local_ports_sync(query.protocol.as_deref(), query.search.as_deref())
    })
    .await
    .map_err(|err| AppError::Internal(format!("port inspection worker failed: {err}")))??;

    Ok(Json(entries))
}

pub async fn kill_port_process(
    Path(pid): Path<u32>,
) -> Result<Json<KillProcessResponse>, AppError> {
    let res = tokio::task::spawn_blocking(move || kill_process_sync(pid))
        .await
        .map_err(|err| AppError::Internal(format!("process termination worker failed: {err}")))??;

    Ok(Json(res))
}

pub async fn lan_drop_status(State(state): State<AppState>) -> Json<LanDropStatus> {
    Json(state.lan_drop.status().await)
}

pub async fn start_lan_drop(
    State(state): State<AppState>,
    Json(payload): Json<StartLanDropRequest>,
) -> Result<Json<LanDropStatus>, AppError> {
    let status = state.lan_drop.start(payload).await?;
    Ok(Json(status))
}

pub async fn stop_lan_drop(State(state): State<AppState>) -> Result<Json<LanDropStatus>, AppError> {
    let status = state.lan_drop.stop().await?;
    Ok(Json(status))
}

pub async fn upload_pc_files(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<Vec<SharedDropFile>>, AppError> {
    let mut added = Vec::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("invalid multipart payload: {err}")))?
    {
        let field_name = field.name().unwrap_or_default().to_string();
        if field_name != "file" && field_name != "files" && field.file_name().is_none() {
            continue;
        }

        let filename = field
            .file_name()
            .map(str::to_string)
            .unwrap_or_else(|| "pc-file.bin".to_string());
        let content_type = field
            .content_type()
            .map(str::to_string)
            .unwrap_or_else(|| "application/octet-stream".to_string());
        let bytes = field
            .bytes()
            .await
            .map_err(|err| AppError::Validation(format!("failed reading uploaded file: {err}")))?
            .to_vec();

        if bytes.is_empty() {
            return Err(AppError::Validation(format!(
                "uploaded file '{filename}' is empty"
            )));
        }

        let meta = state
            .lan_drop
            .add_pc_file(filename, content_type, bytes)
            .await?;
        added.push(meta);
    }

    if added.is_empty() {
        return Err(AppError::Validation(
            "choose at least one non-empty file to share".to_string(),
        ));
    }

    Ok(Json(added))
}

pub async fn download_lan_drop_file(
    State(state): State<AppState>,
    Path(file_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let (meta, bytes) = state.lan_drop.read_file(&file_id).await?;

    let content_type = HeaderValue::from_str(&meta.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition_str = format!("attachment; filename=\"{}\"", meta.filename);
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

pub async fn delete_lan_drop_file(
    State(state): State<AppState>,
    Path(file_id): Path<String>,
) -> Result<StatusCode, AppError> {
    state.lan_drop.delete_file(&file_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
