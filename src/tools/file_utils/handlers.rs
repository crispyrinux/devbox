use std::sync::Arc;

use axum::extract::State;
use axum::Json;

use crate::error::AppError;
use crate::state::AppState;

use super::disk_usage::{analyze_disk_usage, DiskUsageRequest, DiskUsageResponse};
use super::duplicates::{
    move_files_to_recycle_bin, scan_duplicates, DuplicateScanRequest, DuplicateScanResponse,
    TrashFilesRequest, TrashFilesResponse,
};
use super::rename::{
    apply_batch_rename, preview_batch_rename, undo_batch_rename, RenameApplyRequest,
    RenameApplyResponse, RenamePreviewRequest, RenamePreviewResponse, RenameUndoRequest,
    RenameUndoResponse, UndoBatchSummary,
};

pub async fn scan_duplicates_handler(
    Json(req): Json<DuplicateScanRequest>,
) -> Result<Json<DuplicateScanResponse>, AppError> {
    let result = tokio::task::spawn_blocking(move || scan_duplicates(&req))
        .await
        .map_err(|err| AppError::Internal(format!("Duplicate scan worker panicked: {err}")))??;
    Ok(Json(result))
}

pub async fn trash_duplicates_handler(
    Json(req): Json<TrashFilesRequest>,
) -> Result<Json<TrashFilesResponse>, AppError> {
    let result = tokio::task::spawn_blocking(move || move_files_to_recycle_bin(&req))
        .await
        .map_err(|err| AppError::Internal(format!("Recycle Bin worker panicked: {err}")))??;
    Ok(Json(result))
}

pub async fn rename_preview_handler(
    Json(req): Json<RenamePreviewRequest>,
) -> Result<Json<RenamePreviewResponse>, AppError> {
    let result = tokio::task::spawn_blocking(move || preview_batch_rename(&req))
        .await
        .map_err(|err| AppError::Internal(format!("Rename preview worker panicked: {err}")))??;
    Ok(Json(result))
}

pub async fn rename_apply_handler(
    State(state): State<AppState>,
    Json(req): Json<RenameApplyRequest>,
) -> Result<Json<RenameApplyResponse>, AppError> {
    let undo_store = Arc::clone(&state.file_undo);
    let result = tokio::task::spawn_blocking(move || apply_batch_rename(&req, &undo_store))
        .await
        .map_err(|err| AppError::Internal(format!("Rename apply worker panicked: {err}")))??;
    Ok(Json(result))
}

pub async fn rename_undo_handler(
    State(state): State<AppState>,
    Json(req): Json<RenameUndoRequest>,
) -> Result<Json<RenameUndoResponse>, AppError> {
    let undo_store = Arc::clone(&state.file_undo);
    let result = tokio::task::spawn_blocking(move || undo_batch_rename(&req, &undo_store))
        .await
        .map_err(|err| AppError::Internal(format!("Rename undo worker panicked: {err}")))??;
    Ok(Json(result))
}

pub async fn rename_history_handler(State(state): State<AppState>) -> Json<Vec<UndoBatchSummary>> {
    Json(state.file_undo.list())
}

pub async fn disk_usage_handler(
    Json(req): Json<DiskUsageRequest>,
) -> Result<Json<DiskUsageResponse>, AppError> {
    let result = tokio::task::spawn_blocking(move || analyze_disk_usage(&req))
        .await
        .map_err(|err| AppError::Internal(format!("Disk usage worker panicked: {err}")))??;
    Ok(Json(result))
}
