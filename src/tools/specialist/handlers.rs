use axum::extract::{Multipart, State};
use axum::Json;

use crate::ai::agy_cli::AgyCliConfig;
use crate::ai::openai_compat::OpenAiConfig;
use crate::ai::{self, is_loopback_base_url, AiBackendKind, AiProvider};
use crate::error::AppError;
use crate::state::AppState;
use crate::upload::validate_magic_bytes;

use super::evm::{
    checksum_eip55_address, compute_keccak, convert_evm_units, decode_calldata, EvmAddressRequest,
    EvmAddressResponse, EvmCalldataRequest, EvmCalldataResponse, EvmKeccakRequest,
    EvmKeccakResponse, EvmUnitsRequest, EvmUnitsResponse,
};
use super::glb::{inspect_glb_bytes, GlbInspectResponse, MAX_GLB_UPLOAD_BYTES};
use super::markdown_qa::{
    run_markdown_qa, validate_markdown_qa_request, MarkdownQaRequest, MarkdownQaResponse,
};
use super::ocr::{
    probe_specialist_capabilities, run_tesseract_ocr, validate_tesseract_lang, OcrResultResponse,
    SpecialistCapabilities, MAX_OCR_UPLOAD_BYTES,
};

pub async fn capabilities_handler(State(state): State<AppState>) -> Json<SpecialistCapabilities> {
    Json(probe_specialist_capabilities(&state.db).await)
}

pub async fn evm_units_handler(
    Json(req): Json<EvmUnitsRequest>,
) -> Result<Json<EvmUnitsResponse>, AppError> {
    Ok(Json(convert_evm_units(&req)?))
}

pub async fn evm_address_handler(
    Json(req): Json<EvmAddressRequest>,
) -> Result<Json<EvmAddressResponse>, AppError> {
    Ok(Json(checksum_eip55_address(&req.address)?))
}

pub async fn evm_keccak_handler(
    Json(req): Json<EvmKeccakRequest>,
) -> Result<Json<EvmKeccakResponse>, AppError> {
    Ok(Json(compute_keccak(&req)?))
}

pub async fn evm_calldata_handler(
    Json(req): Json<EvmCalldataRequest>,
) -> Result<Json<EvmCalldataResponse>, AppError> {
    Ok(Json(decode_calldata(&req)?))
}

pub async fn glb_inspect_handler(
    mut multipart: Multipart,
) -> Result<Json<GlbInspectResponse>, AppError> {
    let mut uploaded: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("Invalid multipart payload: {err}")))?
    {
        if field.name() == Some("file") || field.file_name().is_some() {
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "asset.glb".to_string());
            let bytes = field
                .bytes()
                .await
                .map_err(|err| AppError::Validation(format!("Failed reading GLB upload: {err}")))?;
            if bytes.len() > MAX_GLB_UPLOAD_BYTES {
                return Err(AppError::Validation(format!(
                    "GLB file exceeds {} MiB limit.",
                    MAX_GLB_UPLOAD_BYTES / (1024 * 1024)
                )));
            }
            uploaded = Some((filename, bytes.to_vec()));
            break;
        }
    }

    let (filename, bytes) =
        uploaded.ok_or_else(|| AppError::Validation("Upload a binary .glb file.".to_string()))?;

    let info = tokio::task::spawn_blocking(move || inspect_glb_bytes(&filename, &bytes))
        .await
        .map_err(|err| AppError::Internal(format!("GLB inspector panicked: {err}")))??;

    Ok(Json(info))
}

pub async fn ocr_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<OcrResultResponse>, AppError> {
    let mut uploaded: Option<(String, Vec<u8>)> = None;
    let mut lang_raw = "eng".to_string();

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
                .map_err(|err| AppError::Validation(format!("Failed reading OCR image: {err}")))?;
            if bytes.len() > MAX_OCR_UPLOAD_BYTES {
                return Err(AppError::Validation(format!(
                    "OCR image exceeds {} MiB limit.",
                    MAX_OCR_UPLOAD_BYTES / (1024 * 1024)
                )));
            }
            let raw = bytes.to_vec();
            validate_magic_bytes(&raw, &["image/png", "image/jpeg", "image/webp"])?;
            uploaded = Some((filename, raw));
        } else if name == "lang" {
            lang_raw = field.text().await.unwrap_or_else(|_| "eng".to_string());
        }
    }

    let (filename, bytes) = uploaded.ok_or_else(|| {
        AppError::Validation("Upload a PNG, JPEG, or WebP image for OCR.".to_string())
    })?;
    let lang = validate_tesseract_lang(&lang_raw)?;

    let scoped = state.temp.create_scoped_dir().await?;
    let ext = match infer::get(&bytes).map(|k| k.extension()) {
        Some("jpg") => "jpg",
        Some("webp") => "webp",
        _ => "png",
    };
    let img_path = scoped.join(format!("input.{ext}"));
    tokio::fs::write(&img_path, &bytes).await?;

    let result = run_tesseract_ocr(&state.db, &img_path, &filename, &lang).await;
    let _ = tokio::fs::remove_dir_all(&scoped).await;

    Ok(Json(result?))
}

pub async fn markdown_qa_handler(
    State(state): State<AppState>,
    Json(req): Json<MarkdownQaRequest>,
) -> Result<Json<MarkdownQaResponse>, AppError> {
    validate_markdown_qa_request(&req)?;

    let ai_settings = ai::repo::get_settings(&state.db).await?;
    let provider = match ai_settings.active_backend {
        AiBackendKind::None => {
            return Err(AppError::Validation(
                "AI Layer is currently Disabled. Enable OpenAI-Compatible API or Antigravity CLI in AI Settings (#ai) before running Markdown Summary / Q&A."
                    .to_string(),
            ));
        }
        AiBackendKind::OpenaiCompat => {
            let api_key = state.secrets.get_secret().await?;
            if api_key.is_none() && !is_loopback_base_url(&ai_settings.base_url) {
                return Err(AppError::Validation(
                    "Save an API key in Windows Credential Manager (AI Settings) before running Markdown Q&A."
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

    let res = run_markdown_qa(&state.http, &provider, &req).await?;
    Ok(Json(res))
}
