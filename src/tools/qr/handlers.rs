use axum::extract::{Multipart, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;

use crate::error::AppError;
use crate::state::AppState;
use crate::tools::qr::generate::{generate_qr, QrGenerateRequest};
use crate::tools::qr::scan::{scan_qr_from_file, QrScanResponse};
use crate::upload::save_multipart_file_scoped;

const MAX_QR_SCAN_BYTES: u64 = 10 * 1024 * 1024;
const ALLOWED_QR_IMAGE_MIMES: &[&str] = &["image/png", "image/jpeg", "image/webp"];

pub async fn generate_qr_handler(
    Json(payload): Json<QrGenerateRequest>,
) -> Result<Response, AppError> {
    let generated = generate_qr(&payload)?;
    let content_type = HeaderValue::from_static(generated.content_type);
    let cache_control = HeaderValue::from_static("no-store");

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, cache_control),
        ],
        generated.bytes,
    )
        .into_response())
}

pub async fn scan_qr_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<QrScanResponse>, AppError> {
    let uploaded = save_multipart_file_scoped(
        &mut multipart,
        &state.temp,
        "file",
        MAX_QR_SCAN_BYTES,
        ALLOWED_QR_IMAGE_MIMES,
    )
    .await?;

    let scan_path = uploaded.file_path.clone();
    let scan_result = tokio::task::spawn_blocking(move || scan_qr_from_file(&scan_path)).await;

    // Always delete the UUID-scoped temp folder regardless of scan success or failure.
    uploaded.cleanup().await;

    let results = scan_result
        .map_err(|err| AppError::Internal(format!("QR scan worker failed: {err}")))??;

    Ok(Json(QrScanResponse {
        filename: uploaded.original_name,
        detected_mime: uploaded.detected_mime,
        byte_len: uploaded.size_bytes,
        results,
    }))
}
