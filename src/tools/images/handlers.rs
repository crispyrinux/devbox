use std::io::ErrorKind;

use axum::extract::{Multipart, Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AppError;
use crate::state::AppState;
use crate::system::preferences::get_preferences;
use crate::upload::validate_magic_bytes;

use super::process::{
    process_batch_with_limits, InputImage, OutputImageFormat, ProcessOptions, ProcessedItemReport,
    ALLOWED_IMAGE_MIMES,
};

#[derive(Debug, Serialize)]
pub struct BatchProcessResponse {
    pub batch_id: String,
    pub download_url: String,
    pub download_filename: String,
    pub download_mime: String,
    pub is_zip: bool,
    pub file_count: usize,
    pub total_original_bytes: usize,
    pub total_output_bytes: usize,
    pub items: Vec<ProcessedItemReport>,
}

#[derive(Debug, Serialize, Deserialize)]
struct BatchDownloadMeta {
    download_filename: String,
    download_mime: String,
}

pub async fn process_images(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<BatchProcessResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let max_files = prefs.max_image_batch_files as usize;
    let max_total_bytes = prefs.max_image_upload_bytes();
    let parallel_chunk = prefs.image_parallel_chunk as usize;

    let mut format = OutputImageFormat::Webp;
    let mut quality: u8 = 85;
    let mut max_width: Option<u32> = None;
    let mut max_height: Option<u32> = None;
    let mut inputs: Vec<InputImage> = Vec::new();
    let mut total_bytes: usize = 0;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("invalid multipart payload: {err}")))?
    {
        let field_name = field.name().unwrap_or_default().to_string();
        let has_filename = field.file_name().is_some();

        if field_name == "files" || field_name == "file" || has_filename {
            if inputs.len() >= max_files {
                return Err(AppError::Validation(format!(
                    "batch exceeds maximum of {max_files} images (adjustable in System & Tools -> Configure)"
                )));
            }

            let original_name = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| format!("image-{}.bin", inputs.len() + 1));

            let bytes = field.bytes().await.map_err(|err| {
                AppError::Validation(format!("failed reading uploaded file: {err}"))
            })?;

            if bytes.is_empty() {
                return Err(AppError::Validation(format!(
                    "uploaded image '{original_name}' is empty"
                )));
            }

            total_bytes = total_bytes.saturating_add(bytes.len());
            if total_bytes > max_total_bytes {
                return Err(AppError::Validation(format!(
                    "batch exceeds maximum total size of {} MiB (adjustable in System & Tools -> Configure)",
                    max_total_bytes / (1024 * 1024)
                )));
            }

            let raw = bytes.to_vec();
            let (mime, _) = validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;

            inputs.push(InputImage {
                filename: original_name,
                mime,
                bytes: raw,
            });
            continue;
        }

        let text = field.text().await.map_err(|err| {
            AppError::Validation(format!("invalid form field '{field_name}': {err}"))
        })?;

        match field_name.as_str() {
            "format" => {
                format = OutputImageFormat::from_form_str(&text)?;
            }
            "quality" => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    quality = trimmed.parse::<u8>().map_err(|_| {
                        AppError::Validation(
                            "quality must be an integer between 1 and 100".to_string(),
                        )
                    })?;
                }
            }
            "max_width" => {
                max_width = parse_optional_dimension(&text, "max_width")?;
            }
            "max_height" => {
                max_height = parse_optional_dimension(&text, "max_height")?;
            }
            _ => {}
        }
    }

    let options = ProcessOptions {
        format,
        quality,
        max_width,
        max_height,
    };
    options.validate()?;

    if inputs.is_empty() {
        return Err(AppError::Validation(
            "please select at least one PNG, JPEG, or WebP image".to_string(),
        ));
    }

    let artifact = tokio::task::spawn_blocking(move || {
        process_batch_with_limits(&inputs, options, max_files, max_total_bytes, parallel_chunk)
    })
    .await
    .map_err(|err| AppError::Internal(format!("image processing worker panicked: {err}")))??;

    let scoped_dir = state.temp.create_scoped_dir().await?;
    let batch_id = scoped_dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| AppError::Internal("failed to allocate batch directory id".to_string()))?
        .to_string();

    let payload_path = scoped_dir.join("payload.bin");
    tokio::fs::write(&payload_path, &artifact.archive_bytes).await?;

    let meta = BatchDownloadMeta {
        download_filename: artifact.download_filename.clone(),
        download_mime: artifact.download_mime.to_string(),
    };
    let meta_json = serde_json::to_vec(&meta)
        .map_err(|err| AppError::Internal(format!("failed to serialize batch metadata: {err}")))?;
    tokio::fs::write(scoped_dir.join("meta.json"), meta_json).await?;

    Ok(Json(BatchProcessResponse {
        download_url: format!("/api/tools/images/download/{batch_id}"),
        batch_id,
        download_filename: artifact.download_filename,
        download_mime: artifact.download_mime.to_string(),
        is_zip: artifact.is_zip,
        file_count: artifact.items.len(),
        total_original_bytes: artifact.total_original_bytes,
        total_output_bytes: artifact.total_output_bytes,
        items: artifact.items,
    }))
}

pub async fn download_batch(
    State(state): State<AppState>,
    Path(batch_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let parsed_id = Uuid::parse_str(batch_id.trim())
        .map_err(|_| AppError::Validation("invalid batch_id UUID".to_string()))?;

    let scoped_dir = state.temp.root().join(parsed_id.to_string());
    let meta_bytes = match tokio::fs::read(scoped_dir.join("meta.json")).await {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Err(AppError::NotFound(format!(
                "processed batch '{parsed_id}' was not found or has expired"
            )));
        }
        Err(err) => return Err(AppError::Io(err)),
    };

    let meta: BatchDownloadMeta = serde_json::from_slice(&meta_bytes)
        .map_err(|err| AppError::Internal(format!("corrupt batch metadata: {err}")))?;

    let payload = match tokio::fs::read(scoped_dir.join("payload.bin")).await {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Err(AppError::NotFound(format!(
                "processed file for batch '{parsed_id}' was not found or has expired"
            )));
        }
        Err(err) => return Err(AppError::Io(err)),
    };

    let content_type = HeaderValue::from_str(&meta.download_mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition_str = format!("attachment; filename=\"{}\"", meta.download_filename);
    let content_disposition = HeaderValue::from_str(&disposition_str)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));

    Ok((
        StatusCode::OK,
        [
            (CONTENT_TYPE, content_type),
            (CONTENT_DISPOSITION, content_disposition),
            (CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        payload,
    ))
}

fn parse_optional_dimension(raw: &str, field_name: &str) -> Result<Option<u32>, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed = trimmed
        .parse::<u32>()
        .map_err(|_| AppError::Validation(format!("{field_name} must be a positive integer")))?;
    Ok(Some(parsed))
}
