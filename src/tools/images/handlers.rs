use std::io::ErrorKind;

use axum::extract::{Multipart, Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ai::agy_cli::AgyCliConfig;
use crate::ai::openai_compat::OpenAiConfig;
use crate::ai::{self, is_loopback_base_url, AiBackendKind, AiProvider};
use crate::error::AppError;
use crate::jobs::model::JobRecord;
use crate::state::AppState;
use crate::system::cli_paths::resolve_cli;
use crate::system::preferences::get_preferences;
use crate::system::probe::probe_resolved_version;
use crate::upload::validate_magic_bytes;

use super::pixel_code::{
    generate_pixel_code, PixelCodeFormat, PixelCodeOptions, PixelCodeResponse, PixelResizeFilter,
};
use super::preprocess::{
    parse_hex_rgb, parse_palette_remap_json, preprocess_image_bytes, resolve_preprocess_download,
    save_preprocess_output, CropRect, KnockoutMode, PreprocessOptions, PreprocessResponse,
};
use super::process::{
    process_batch_with_limits, InputImage, OutputImageFormat, ProcessOptions, ProcessedItemReport,
    ALLOWED_IMAGE_MIMES,
};
use super::svg_ai::{
    run_svg_ai_refine, validate_refine_svg_request, RefineSvgRequest, RefineSvgResponse,
};
use super::upscale::{
    discover_models_dir, list_available_models, run_upscale_job, validate_model_files_present,
    UpscaleModel, REALESRGAN_INSTALL_HINT,
};
use super::vectorize::{
    resolve_svg_download, save_svg_output, vectorize_image_bytes, VectorizeOptions,
    VectorizePreset, VectorizeResponse,
};

#[derive(Debug, Serialize)]
pub struct ImageCapabilities {
    pub preprocess_available: bool,
    pub vtracer_available: bool,
    pub realesrgan_available: bool,
    pub realesrgan_version: Option<String>,
    pub realesrgan_models: Vec<String>,
    pub realesrgan_install_hint: &'static str,
    pub ai_backend: String,
}

#[derive(Debug, Deserialize)]
pub struct InlineDownloadQuery {
    #[serde(default)]
    pub inline: bool,
}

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

pub async fn capabilities_handler(State(state): State<AppState>) -> Json<ImageCapabilities> {
    let (esr_cmd, ai_res) = tokio::join!(
        resolve_cli(&state.db, "realesrgan-ncnn-vulkan"),
        ai::repo::get_settings(&state.db)
    );
    let realesrgan_version = probe_resolved_version(&esr_cmd, &["-h"]).await;
    let models_dir = discover_models_dir(&esr_cmd);
    let realesrgan_models = list_available_models(models_dir.as_deref());
    let ai_backend = ai_res
        .map(|s| s.active_backend.as_str().to_string())
        .unwrap_or_else(|_| "none".to_string());

    Json(ImageCapabilities {
        preprocess_available: true,
        vtracer_available: true,
        realesrgan_available: realesrgan_version.is_some(),
        realesrgan_version,
        realesrgan_models,
        realesrgan_install_hint: REALESRGAN_INSTALL_HINT,
        ai_backend,
    })
}

fn parse_bool_flag(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes" | "on"
    )
}

pub async fn preprocess_image_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<PreprocessResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let max_bytes = prefs.max_image_upload_bytes();

    let mut uploaded: Option<(String, Vec<u8>)> = None;
    let mut source_job_id: Option<String> = None;
    let mut source_preprocess_id: Option<String> = None;
    let mut crop_x: Option<u32> = None;
    let mut crop_y: Option<u32> = None;
    let mut crop_w: Option<u32> = None;
    let mut crop_h: Option<u32> = None;
    let mut opts = PreprocessOptions::default();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("Invalid multipart payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || field.file_name().is_some() {
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "image.png".to_string());
            let bytes = field
                .bytes()
                .await
                .map_err(|err| AppError::Validation(format!("Failed reading upload: {err}")))?;
            if bytes.is_empty() {
                return Err(AppError::Validation("Uploaded image is empty.".to_string()));
            }
            if bytes.len() > max_bytes {
                return Err(AppError::Validation(format!(
                    "Image exceeds {} MiB limit (adjustable in System & Tools -> Configure).",
                    max_bytes / (1024 * 1024)
                )));
            }
            let raw = bytes.to_vec();
            validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
            uploaded = Some((filename, raw));
            continue;
        }

        let text = field
            .text()
            .await
            .map_err(|err| AppError::Validation(format!("Invalid field '{name}': {err}")))?;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        match name.as_str() {
            "source_job_id" => source_job_id = Some(trimmed.to_string()),
            "source_preprocess_id" => source_preprocess_id = Some(trimmed.to_string()),
            "crop_x" => {
                crop_x = Some(trimmed.parse::<u32>().map_err(|_| {
                    AppError::Validation("crop_x must be a non-negative integer.".to_string())
                })?);
            }
            "crop_y" => {
                crop_y = Some(trimmed.parse::<u32>().map_err(|_| {
                    AppError::Validation("crop_y must be a non-negative integer.".to_string())
                })?);
            }
            "crop_w" => {
                crop_w = Some(trimmed.parse::<u32>().map_err(|_| {
                    AppError::Validation("crop_w must be a positive integer.".to_string())
                })?);
            }
            "crop_h" => {
                crop_h = Some(trimmed.parse::<u32>().map_err(|_| {
                    AppError::Validation("crop_h must be a positive integer.".to_string())
                })?);
            }
            "knockout_mode" => opts.knockout_mode = KnockoutMode::from_form_str(trimmed)?,
            "knockout_color" => opts.knockout_rgb = Some(parse_hex_rgb(trimmed)?),
            "fade_ink_color" => opts.fade_ink_rgb = Some(parse_hex_rgb(trimmed)?),
            "knockout_tolerance" => {
                opts.knockout_tolerance = trimmed.parse::<u8>().map_err(|_| {
                    AppError::Validation("knockout_tolerance must be 0..=100.".to_string())
                })?;
            }
            "knockout_edge_only" => opts.knockout_edge_only = parse_bool_flag(trimmed),
            "smooth_radius" => {
                opts.smooth_radius = trimmed.parse::<u8>().map_err(|_| {
                    AppError::Validation("smooth_radius must be 0..=3.".to_string())
                })?;
            }
            "quantize_colors" => {
                let lower = trimmed.to_ascii_lowercase();
                if lower == "0" || lower == "off" || lower == "none" {
                    opts.quantize_colors = None;
                } else {
                    let k = trimmed.parse::<u8>().map_err(|_| {
                        AppError::Validation(
                            "quantize_colors must be off (0) or an integer (2..=16).".to_string(),
                        )
                    })?;
                    opts.quantize_colors = Some(k);
                }
            }
            "palette_remap" => {
                opts.palette_remap = parse_palette_remap_json(trimmed)?;
            }
            _ => {}
        }
    }

    opts.crop = match (crop_x, crop_y, crop_w, crop_h) {
        (Some(x), Some(y), Some(width), Some(height)) => Some(CropRect {
            x,
            y,
            width,
            height,
        }),
        (None, None, None, None) => None,
        _ => {
            return Err(AppError::Validation(
                "Provide all four crop fields (crop_x, crop_y, crop_w, crop_h) or none."
                    .to_string(),
            ));
        }
    };
    opts.validate()?;

    let temp_dir = state.temp.root().to_path_buf();
    let (filename, bytes) = if let Some(pair) = uploaded {
        pair
    } else if let Some(pre_id) = source_preprocess_id {
        let (path, pre_name) = resolve_preprocess_download(&temp_dir, &pre_id)?;
        let raw = tokio::fs::read(&path).await?;
        if raw.len() > max_bytes {
            return Err(AppError::Validation(format!(
                "Preprocessed image exceeds {} MiB limit.",
                max_bytes / (1024 * 1024)
            )));
        }
        validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
        (pre_name, raw)
    } else if let Some(job_id) = source_job_id {
        let (path, job_filename, _mime) = state.jobs.resolve_download(&job_id).await?;
        let raw = tokio::fs::read(&path).await?;
        if raw.len() > max_bytes {
            return Err(AppError::Validation(format!(
                "Upscaled job output exceeds {} MiB limit.",
                max_bytes / (1024 * 1024)
            )));
        }
        validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
        (job_filename, raw)
    } else {
        return Err(AppError::Validation(
            "Upload a PNG, JPEG, or WebP image (or pass source_job_id / source_preprocess_id) to preprocess."
                .to_string(),
        ));
    };

    let knockout_mode = opts.knockout_mode;
    let smooth_radius = opts.smooth_radius;
    let quantize_colors = if knockout_mode == KnockoutMode::SoftAlpha {
        None
    } else {
        opts.quantize_colors
    };

    let filename_for_task = filename.clone();
    let (out, id, download_filename) = tokio::task::spawn_blocking(move || {
        let out = preprocess_image_bytes(&bytes, opts)?;
        let (id, dl_name) = save_preprocess_output(&temp_dir, &filename_for_task, &out.png_bytes)?;
        Ok::<_, AppError>((out, id, dl_name))
    })
    .await
    .map_err(|err| AppError::Internal(format!("preprocess worker panicked: {err}")))??;

    let download_url = format!("/api/tools/images/preprocess/download/{id}");
    let preview_url = format!("{download_url}?inline=true");

    Ok(Json(PreprocessResponse {
        id,
        filename,
        source_width: out.source_width,
        source_height: out.source_height,
        output_width: out.output_width,
        output_height: out.output_height,
        knockout_mode: knockout_mode.as_str().to_string(),
        removed_bg_pixels: out.removed_bg_pixels,
        soft_alpha_pixels: out.soft_alpha_pixels,
        detected_bg_hex: out.detected_bg_hex,
        fade_ink_hex: out.fade_ink_hex,
        smooth_radius,
        quantize_colors,
        remapped_pixels: out.remapped_pixels,
        palette: out.palette,
        byte_size: out.png_bytes.len(),
        duration_ms: out.duration_ms,
        download_filename,
        preview_url,
        download_url,
    }))
}

pub async fn download_preprocess_png(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<InlineDownloadQuery>,
) -> Result<impl IntoResponse, AppError> {
    let temp_dir = state.temp.root().to_path_buf();
    let (path, filename) = resolve_preprocess_download(&temp_dir, &id)?;
    let bytes = tokio::fs::read(&path).await?;

    let disposition_kind = if query.inline { "inline" } else { "attachment" };
    let disposition_str = format!("{disposition_kind}; filename=\"{filename}\"");
    let content_disposition = HeaderValue::from_str(&disposition_str)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));

    Ok((
        StatusCode::OK,
        [
            (CONTENT_TYPE, HeaderValue::from_static("image/png")),
            (CONTENT_DISPOSITION, content_disposition),
            (CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    ))
}

pub async fn upscale_image_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<JobRecord>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let max_bytes = prefs.max_image_upload_bytes();

    let mut uploaded: Option<(String, &'static str, Vec<u8>)> = None;
    let mut source_preprocess_id: Option<String> = None;
    let mut model = UpscaleModel::default();
    let mut scale: u8 = 4;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("Invalid multipart payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || field.file_name().is_some() {
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "image.png".to_string());
            let bytes = field
                .bytes()
                .await
                .map_err(|err| AppError::Validation(format!("Failed reading upload: {err}")))?;
            if bytes.is_empty() {
                return Err(AppError::Validation("Uploaded image is empty.".to_string()));
            }
            if bytes.len() > max_bytes {
                return Err(AppError::Validation(format!(
                    "Image exceeds {} MiB limit (adjustable in System & Tools -> Configure).",
                    max_bytes / (1024 * 1024)
                )));
            }
            let raw = bytes.to_vec();
            let (mime, _) = validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
            let ext = match mime {
                "image/jpeg" => "jpg",
                "image/webp" => "webp",
                _ => "png",
            };
            uploaded = Some((filename, ext, raw));
            continue;
        }

        let text = field
            .text()
            .await
            .map_err(|err| AppError::Validation(format!("Invalid field '{name}': {err}")))?;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        match name.as_str() {
            "source_preprocess_id" => source_preprocess_id = Some(trimmed.to_string()),
            "model" => model = UpscaleModel::from_form_str(trimmed)?,
            "scale" => {
                scale = trimmed
                    .parse::<u8>()
                    .map_err(|_| AppError::Validation("scale must be 2, 3, or 4.".to_string()))?;
            }
            _ => {}
        }
    }

    let (filename, ext, bytes) = if let Some(triple) = uploaded {
        triple
    } else if let Some(pre_id) = source_preprocess_id {
        let temp_dir = state.temp.root().to_path_buf();
        let (path, pre_name) = resolve_preprocess_download(&temp_dir, &pre_id)?;
        let raw = tokio::fs::read(&path).await?;
        if raw.len() > max_bytes {
            return Err(AppError::Validation(format!(
                "Preprocessed image exceeds {} MiB limit (adjustable in System & Tools -> Configure).",
                max_bytes / (1024 * 1024)
            )));
        }
        validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
        (pre_name, "png", raw)
    } else {
        return Err(AppError::Validation(
            "Upload a PNG, JPEG, or WebP image (or pass source_preprocess_id) to upscale."
                .to_string(),
        ));
    };
    let validated_scale = model.validate_scale(scale)?;

    let esr_cmd = resolve_cli(&state.db, "realesrgan-ncnn-vulkan").await;
    if probe_resolved_version(&esr_cmd, &["-h"]).await.is_none() {
        return Err(AppError::External(format!(
            "realesrgan-ncnn-vulkan is not installed or configured. {REALESRGAN_INSTALL_HINT}"
        )));
    }
    let models_dir = discover_models_dir(&esr_cmd);
    validate_model_files_present(models_dir.as_deref(), model, validated_scale)?;

    let job_title = format!(
        "AI Upscale ({}, {}x): {filename}",
        model.as_cli_name(),
        validated_scale
    );
    let summary = serde_json::json!({
        "filename": filename,
        "model": model.as_cli_name(),
        "scale": validated_scale,
    });

    let record = state
        .jobs
        .submit("image_upscale", &job_title, summary, move |ctx| {
            run_upscale_job(
                ctx,
                esr_cmd,
                models_dir,
                filename,
                ext,
                bytes,
                model,
                validated_scale,
            )
        })
        .await?;

    Ok(Json(record))
}

pub async fn vectorize_image_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<VectorizeResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let max_bytes = prefs.max_image_upload_bytes();

    let mut uploaded: Option<(String, Vec<u8>)> = None;
    let mut source_job_id: Option<String> = None;
    let mut source_preprocess_id: Option<String> = None;
    let mut opts = VectorizeOptions::default();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("Invalid multipart payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || field.file_name().is_some() {
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "image.png".to_string());
            let bytes = field
                .bytes()
                .await
                .map_err(|err| AppError::Validation(format!("Failed reading upload: {err}")))?;
            if bytes.is_empty() {
                return Err(AppError::Validation("Uploaded image is empty.".to_string()));
            }
            if bytes.len() > max_bytes {
                return Err(AppError::Validation(format!(
                    "Image exceeds {} MiB limit (adjustable in System & Tools -> Configure).",
                    max_bytes / (1024 * 1024)
                )));
            }
            let raw = bytes.to_vec();
            validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
            uploaded = Some((filename, raw));
            continue;
        }

        let text = field
            .text()
            .await
            .map_err(|err| AppError::Validation(format!("Invalid field '{name}': {err}")))?;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        match name.as_str() {
            "source_job_id" => source_job_id = Some(trimmed.to_string()),
            "source_preprocess_id" => source_preprocess_id = Some(trimmed.to_string()),
            "preset" => opts.preset = VectorizePreset::from_form_str(trimmed)?,
            "color_precision" => {
                opts.color_precision = Some(trimmed.parse::<i32>().map_err(|_| {
                    AppError::Validation("color_precision must be an integer (1..=8)".to_string())
                })?);
            }
            "filter_speckle" => {
                opts.filter_speckle = Some(trimmed.parse::<usize>().map_err(|_| {
                    AppError::Validation("filter_speckle must be an integer (0..=64)".to_string())
                })?);
            }
            "corner_threshold" => {
                opts.corner_threshold = Some(trimmed.parse::<i32>().map_err(|_| {
                    AppError::Validation(
                        "corner_threshold must be an integer (0..=180)".to_string(),
                    )
                })?);
            }
            "layer_difference" => {
                opts.layer_difference = Some(trimmed.parse::<i32>().map_err(|_| {
                    AppError::Validation(
                        "layer_difference must be an integer (1..=128)".to_string(),
                    )
                })?);
            }
            "max_trace_dim" => {
                opts.max_trace_dim = trimmed.parse::<u32>().map_err(|_| {
                    AppError::Validation(
                        "max_trace_dim must be an integer (256..=2048)".to_string(),
                    )
                })?;
            }
            "group_by_color" => {
                opts.group_by_color = parse_bool_flag(trimmed);
            }
            _ => {}
        }
    }

    let temp_dir = state.temp.root().to_path_buf();
    let (filename, bytes) = if let Some(pair) = uploaded {
        pair
    } else if let Some(pre_id) = source_preprocess_id {
        let (path, pre_name) = resolve_preprocess_download(&temp_dir, &pre_id)?;
        let raw = tokio::fs::read(&path).await?;
        if raw.len() > max_bytes {
            return Err(AppError::Validation(format!(
                "Preprocessed image exceeds {} MiB limit (adjustable in System & Tools -> Configure).",
                max_bytes / (1024 * 1024)
            )));
        }
        validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
        (pre_name, raw)
    } else if let Some(job_id) = source_job_id {
        let (path, job_filename, _mime) = state.jobs.resolve_download(&job_id).await?;
        let raw = tokio::fs::read(&path).await?;
        if raw.len() > max_bytes {
            return Err(AppError::Validation(format!(
                "Upscaled job output exceeds {} MiB limit (adjustable in System & Tools -> Configure).",
                max_bytes / (1024 * 1024)
            )));
        }
        validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
        (job_filename, raw)
    } else {
        return Err(AppError::Validation(
            "Upload a PNG, JPEG, or WebP image (or pass source_job_id / source_preprocess_id) to vectorize."
                .to_string(),
        ));
    };
    opts.validate()?;

    let filename_for_task = filename.clone();
    let (res, id, download_filename) = tokio::task::spawn_blocking(move || {
        let out = vectorize_image_bytes(&bytes, opts)?;
        let (id, dl_name) = save_svg_output(&temp_dir, &filename_for_task, &out.svg)?;
        Ok::<_, AppError>((out, id, dl_name))
    })
    .await
    .map_err(|err| AppError::Internal(format!("vtracer worker panicked: {err}")))??;

    let download_url = format!("/api/tools/images/vectorize/download/{id}");
    Ok(Json(VectorizeResponse {
        id,
        filename,
        preset: opts.preset.as_str().to_string(),
        source_width: res.source_width,
        source_height: res.source_height,
        traced_width: res.traced_width,
        traced_height: res.traced_height,
        path_count: res.path_count,
        grouped_by_color: res.grouped_by_color,
        color_groups: res.color_groups,
        byte_size: res.svg.len(),
        duration_ms: res.duration_ms,
        svg: res.svg,
        download_filename,
        download_url,
    }))
}

pub async fn download_vectorize_svg(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let temp_dir = state.temp.root().to_path_buf();
    let (path, filename) = resolve_svg_download(&temp_dir, &id)?;
    let bytes = tokio::fs::read(&path).await?;

    let disposition_str = format!("attachment; filename=\"{filename}\"");
    let content_disposition = HeaderValue::from_str(&disposition_str)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));

    Ok((
        StatusCode::OK,
        [
            (
                CONTENT_TYPE,
                HeaderValue::from_static("image/svg+xml; charset=utf-8"),
            ),
            (CONTENT_DISPOSITION, content_disposition),
            (CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    ))
}

pub async fn pixel_code_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<PixelCodeResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let max_bytes = prefs.max_image_upload_bytes();

    let mut uploaded: Option<(String, &'static str, Vec<u8>)> = None;
    let mut opts = PixelCodeOptions::default();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("Invalid multipart payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || field.file_name().is_some() {
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "sprite.png".to_string());
            let bytes = field
                .bytes()
                .await
                .map_err(|err| AppError::Validation(format!("Failed reading upload: {err}")))?;
            if bytes.is_empty() {
                return Err(AppError::Validation("Uploaded image is empty.".to_string()));
            }
            if bytes.len() > max_bytes {
                return Err(AppError::Validation(format!(
                    "Image exceeds {} MiB limit.",
                    max_bytes / (1024 * 1024)
                )));
            }
            let raw = bytes.to_vec();
            let (mime, _) = validate_magic_bytes(&raw, &ALLOWED_IMAGE_MIMES)?;
            uploaded = Some((filename, mime, raw));
            continue;
        }

        let text = field
            .text()
            .await
            .map_err(|err| AppError::Validation(format!("Invalid field '{name}': {err}")))?;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        match name.as_str() {
            "format" => opts.format = PixelCodeFormat::from_form_str(trimmed)?,
            "target_width" => {
                opts.target_width = trimmed.parse::<u32>().map_err(|_| {
                    AppError::Validation("target_width must be an integer (8..=128)".to_string())
                })?;
            }
            "pixel_size_px" => {
                opts.pixel_size_px = trimmed.parse::<u32>().map_err(|_| {
                    AppError::Validation("pixel_size_px must be an integer (1..=24)".to_string())
                })?;
            }
            "filter" => opts.filter = PixelResizeFilter::from_form_str(trimmed)?,
            "invert_1bit" => {
                let lower = trimmed.to_ascii_lowercase();
                opts.invert_1bit = lower == "true" || lower == "1" || lower == "yes";
            }
            _ => {}
        }
    }

    let (filename, mime, bytes) = uploaded.ok_or_else(|| {
        AppError::Validation(
            "Upload a PNG, JPEG, or WebP image for pixel-to-code export.".to_string(),
        )
    })?;

    let res =
        tokio::task::spawn_blocking(move || generate_pixel_code(&filename, mime, &bytes, opts))
            .await
            .map_err(|err| AppError::Internal(format!("pixel-code worker panicked: {err}")))??;

    Ok(Json(res))
}

pub async fn refine_svg_ai_handler(
    State(state): State<AppState>,
    Json(req): Json<RefineSvgRequest>,
) -> Result<Json<RefineSvgResponse>, AppError> {
    validate_refine_svg_request(&req)?;

    let ai_settings = ai::repo::get_settings(&state.db).await?;
    let provider = match ai_settings.active_backend {
        AiBackendKind::None => {
            return Err(AppError::Validation(
                "AI Layer is currently Disabled. Enable Antigravity CLI or OpenAI-Compatible API in AI Settings (#ai) before refining SVG with AI."
                    .to_string(),
            ));
        }
        AiBackendKind::OpenaiCompat => {
            let api_key = state.secrets.get_secret().await?;
            if api_key.is_none() && !is_loopback_base_url(&ai_settings.base_url) {
                return Err(AppError::Validation(
                    "Save an API key in Windows Credential Manager (AI Settings) before refining SVG."
                        .to_string(),
                ));
            }
            AiProvider::OpenAiCompat(OpenAiConfig {
                base_url: ai_settings.base_url,
                model: ai_settings.model,
                api_key,
            })
        }
        AiBackendKind::AgyCli => AiProvider::AgyCli(AgyCliConfig {
            binary: "agy".to_string(),
            model: if ai_settings.model.trim().is_empty() {
                None
            } else {
                Some(ai_settings.model)
            },
            timeout_secs: 60,
        }),
    };

    let res = run_svg_ai_refine(&state.http, &provider, &req).await?;
    Ok(Json(res))
}
