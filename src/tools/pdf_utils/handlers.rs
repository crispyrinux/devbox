use std::collections::HashMap;

use axum::extract::{Multipart, Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;

use crate::error::AppError;
use crate::state::AppState;
use crate::system::preferences::get_preferences;
use crate::upload::validate_magic_bytes;

use super::ops::{
    compress_pdf, inspect_pdf, merge_pdfs, organize_pdf, resolve_pdf_download, rotate_pdf,
    save_pdf_output, split_pdf, watermark_pdf, OrganizePageSpec, PdfInspectResponse,
    PdfToolResponse, WatermarkPosition,
};

#[derive(Debug, Deserialize)]
pub struct PdfDownloadQuery {
    pub inline: Option<bool>,
}

struct ParsedPdfMultipart {
    fields: HashMap<String, String>,
    files: Vec<(String, Vec<u8>)>,
    total_bytes: usize,
}

async fn parse_pdf_multipart(
    mut multipart: Multipart,
    max_files: usize,
    max_total_bytes: usize,
) -> Result<ParsedPdfMultipart, AppError> {
    let mut fields = HashMap::new();
    let mut files = Vec::new();
    let mut total_bytes = 0usize;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("Invalid multipart payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || name == "files" || field.file_name().is_some() {
            if files.len() >= max_files {
                return Err(AppError::Validation(format!(
                    "Upload at most {max_files} PDF file(s) for this operation (adjustable in System & Tools -> Configure)."
                )));
            }
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "document.pdf".to_string());
            let bytes = field.bytes().await.map_err(|err| {
                AppError::Validation(format!("Failed reading uploaded file '{filename}': {err}"))
            })?;
            total_bytes = total_bytes.saturating_add(bytes.len());
            if total_bytes > max_total_bytes {
                return Err(AppError::Validation(format!(
                    "Total PDF upload exceeds {} MiB limit (adjustable in System & Tools -> Configure).",
                    max_total_bytes / (1024 * 1024)
                )));
            }
            let raw = bytes.to_vec();
            validate_magic_bytes(&raw, &["application/pdf"])?;
            files.push((filename, raw));
        } else {
            let text = field
                .text()
                .await
                .map_err(|err| AppError::Validation(format!("Invalid field '{name}': {err}")))?;
            fields.insert(name, text);
        }
    }

    if files.is_empty() {
        return Err(AppError::Validation(
            "Upload at least one valid PDF file.".to_string(),
        ));
    }

    Ok(ParsedPdfMultipart {
        fields,
        files,
        total_bytes,
    })
}

fn build_tool_response(
    operation: &str,
    id: String,
    download_filename: String,
    input_bytes: usize,
    output_bytes: usize,
    page_count: usize,
    include_saved_pct: bool,
) -> PdfToolResponse {
    let saved_pct = if include_saved_pct && input_bytes > 0 {
        let diff = (input_bytes as f32) - (output_bytes as f32);
        Some(((diff / (input_bytes as f32)) * 1000.0).round() / 10.0)
    } else {
        None
    };

    let download_url = format!("/api/tools/pdf/download/{id}");
    let inline_preview_url = format!("/api/tools/pdf/download/{id}?inline=true");

    PdfToolResponse {
        operation: operation.to_string(),
        id,
        input_bytes,
        output_bytes,
        saved_pct,
        page_count,
        download_filename,
        download_url,
        inline_preview_url,
    }
}

pub async fn inspect_handler(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<PdfInspectResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let parsed = parse_pdf_multipart(multipart, 1, prefs.max_pdf_upload_bytes()).await?;
    let (filename, bytes) = parsed
        .files
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Validation("Upload a PDF file to inspect.".to_string()))?;

    let info = tokio::task::spawn_blocking(move || inspect_pdf(&filename, &bytes))
        .await
        .map_err(|err| AppError::Internal(format!("PDF inspect worker panicked: {err}")))??;

    Ok(Json(info))
}

pub async fn merge_handler(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<PdfToolResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let parsed = parse_pdf_multipart(
        multipart,
        prefs.max_pdf_merge_files as usize,
        prefs.max_pdf_upload_bytes(),
    )
    .await?;
    if parsed.files.len() < 2 {
        return Err(AppError::Validation(
            "Upload at least 2 PDF files to merge.".to_string(),
        ));
    }

    let first_name = parsed.files[0].0.clone();
    let input_bytes = parsed.total_bytes;
    let pdf_list: Vec<Vec<u8>> = parsed.files.into_iter().map(|(_, b)| b).collect();
    let temp_dir = state.temp.root().to_path_buf();

    let (id, filename, out_len, page_count) = tokio::task::spawn_blocking(move || {
        let (merged_bytes, page_count) = merge_pdfs(&pdf_list)?;
        let out_len = merged_bytes.len();
        let (id, filename) = save_pdf_output(&temp_dir, &first_name, "merged", &merged_bytes)?;
        Ok::<_, AppError>((id, filename, out_len, page_count))
    })
    .await
    .map_err(|err| AppError::Internal(format!("PDF merge worker panicked: {err}")))??;

    Ok(Json(build_tool_response(
        "merge",
        id,
        filename,
        input_bytes,
        out_len,
        page_count,
        false,
    )))
}

pub async fn split_handler(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<PdfToolResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let parsed = parse_pdf_multipart(multipart, 1, prefs.max_pdf_upload_bytes()).await?;
    let ranges = parsed
        .fields
        .get("ranges")
        .or_else(|| parsed.fields.get("pages"))
        .cloned()
        .unwrap_or_default();
    let input_bytes = parsed.total_bytes;
    let (orig_name, bytes) = parsed
        .files
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Validation("Upload a PDF file to split.".to_string()))?;
    let temp_dir = state.temp.root().to_path_buf();

    let (id, filename, out_len, page_count) = tokio::task::spawn_blocking(move || {
        let (split_bytes, page_count) = split_pdf(&bytes, &ranges)?;
        let out_len = split_bytes.len();
        let (id, filename) = save_pdf_output(&temp_dir, &orig_name, "split", &split_bytes)?;
        Ok::<_, AppError>((id, filename, out_len, page_count))
    })
    .await
    .map_err(|err| AppError::Internal(format!("PDF split worker panicked: {err}")))??;

    Ok(Json(build_tool_response(
        "split",
        id,
        filename,
        input_bytes,
        out_len,
        page_count,
        false,
    )))
}

pub async fn rotate_handler(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<PdfToolResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let parsed = parse_pdf_multipart(multipart, 1, prefs.max_pdf_upload_bytes()).await?;
    let angle: i64 = parsed
        .fields
        .get("angle")
        .map(String::as_str)
        .unwrap_or("90")
        .trim()
        .parse()
        .map_err(|_| AppError::Validation("Rotation angle must be 90, 180, or 270.".to_string()))?;
    let pages_expr = parsed.fields.get("pages").cloned();
    let input_bytes = parsed.total_bytes;
    let (orig_name, bytes) = parsed
        .files
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Validation("Upload a PDF file to rotate.".to_string()))?;
    let temp_dir = state.temp.root().to_path_buf();

    let (id, filename, out_len, page_count) = tokio::task::spawn_blocking(move || {
        let (rot_bytes, page_count) = rotate_pdf(&bytes, angle, pages_expr.as_deref())?;
        let out_len = rot_bytes.len();
        let (id, filename) = save_pdf_output(&temp_dir, &orig_name, "rotated", &rot_bytes)?;
        Ok::<_, AppError>((id, filename, out_len, page_count))
    })
    .await
    .map_err(|err| AppError::Internal(format!("PDF rotate worker panicked: {err}")))??;

    Ok(Json(build_tool_response(
        "rotate",
        id,
        filename,
        input_bytes,
        out_len,
        page_count,
        false,
    )))
}

pub async fn watermark_handler(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<PdfToolResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let parsed = parse_pdf_multipart(multipart, 1, prefs.max_pdf_upload_bytes()).await?;
    let text = parsed.fields.get("text").cloned().unwrap_or_default();
    let font_size: u16 = parsed
        .fields
        .get("font_size")
        .map(String::as_str)
        .unwrap_or("42")
        .trim()
        .parse()
        .map_err(|_| AppError::Validation("Font size must be an integer (14..=96).".to_string()))?;
    let position = WatermarkPosition::from_form_str(
        parsed
            .fields
            .get("position")
            .map(String::as_str)
            .unwrap_or("center"),
    )?;
    let pages_expr = parsed.fields.get("pages").cloned();
    let input_bytes = parsed.total_bytes;
    let (orig_name, bytes) = parsed
        .files
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Validation("Upload a PDF file to watermark.".to_string()))?;
    let temp_dir = state.temp.root().to_path_buf();

    let (id, filename, out_len, page_count) = tokio::task::spawn_blocking(move || {
        let (wm_bytes, page_count) =
            watermark_pdf(&bytes, &text, font_size, position, pages_expr.as_deref())?;
        let out_len = wm_bytes.len();
        let (id, filename) = save_pdf_output(&temp_dir, &orig_name, "watermarked", &wm_bytes)?;
        Ok::<_, AppError>((id, filename, out_len, page_count))
    })
    .await
    .map_err(|err| AppError::Internal(format!("PDF watermark worker panicked: {err}")))??;

    Ok(Json(build_tool_response(
        "watermark",
        id,
        filename,
        input_bytes,
        out_len,
        page_count,
        false,
    )))
}

pub async fn compress_handler(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<PdfToolResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let parsed = parse_pdf_multipart(multipart, 1, prefs.max_pdf_upload_bytes()).await?;
    let input_bytes = parsed.total_bytes;
    let (orig_name, bytes) = parsed
        .files
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Validation("Upload a PDF file to compress.".to_string()))?;
    let temp_dir = state.temp.root().to_path_buf();

    let (id, filename, out_len, page_count) = tokio::task::spawn_blocking(move || {
        let (comp_bytes, page_count) = compress_pdf(&bytes)?;
        let out_len = comp_bytes.len();
        let (id, filename) = save_pdf_output(&temp_dir, &orig_name, "compressed", &comp_bytes)?;
        Ok::<_, AppError>((id, filename, out_len, page_count))
    })
    .await
    .map_err(|err| AppError::Internal(format!("PDF compress worker panicked: {err}")))??;

    Ok(Json(build_tool_response(
        "compress",
        id,
        filename,
        input_bytes,
        out_len,
        page_count,
        true,
    )))
}

pub async fn organize_handler(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<PdfToolResponse>, AppError> {
    let prefs = get_preferences(&state.db).await?;
    let parsed = parse_pdf_multipart(multipart, 1, prefs.max_pdf_upload_bytes()).await?;
    let plan_raw = parsed
        .fields
        .get("plan")
        .map(String::as_str)
        .unwrap_or("")
        .trim();
    if plan_raw.is_empty() {
        return Err(AppError::Validation(
            "Missing page organization plan JSON.".to_string(),
        ));
    }
    let plan: Vec<OrganizePageSpec> = serde_json::from_str(plan_raw).map_err(|err| {
        AppError::Validation(format!("Invalid page organization plan JSON: {err}"))
    })?;

    let input_bytes = parsed.total_bytes;
    let (orig_name, bytes) = parsed
        .files
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Validation("Upload a PDF file to organize.".to_string()))?;
    let temp_dir = state.temp.root().to_path_buf();

    let (id, filename, out_len, page_count) = tokio::task::spawn_blocking(move || {
        let (org_bytes, page_count) = organize_pdf(&bytes, &plan)?;
        let out_len = org_bytes.len();
        let (id, filename) = save_pdf_output(&temp_dir, &orig_name, "organized", &org_bytes)?;
        Ok::<_, AppError>((id, filename, out_len, page_count))
    })
    .await
    .map_err(|err| AppError::Internal(format!("PDF organize worker panicked: {err}")))??;

    Ok(Json(build_tool_response(
        "organize",
        id,
        filename,
        input_bytes,
        out_len,
        page_count,
        false,
    )))
}

pub async fn download_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<PdfDownloadQuery>,
) -> Result<impl IntoResponse, AppError> {
    let temp_dir = state.temp.root().to_path_buf();
    let (path, filename) = resolve_pdf_download(&temp_dir, &id)?;
    let bytes = tokio::fs::read(&path).await?;

    let disposition_kind = if query.inline.unwrap_or(false) {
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
            (CONTENT_TYPE, HeaderValue::from_static("application/pdf")),
            (CONTENT_DISPOSITION, content_disposition),
            (CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    ))
}
