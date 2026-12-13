use std::collections::HashMap;
use std::io::ErrorKind;

use axum::extract::{Multipart, Path, State};
use axum::Json;

use crate::ai::agy_cli::AgyCliConfig;
use crate::ai::openai_compat::OpenAiConfig;
use crate::ai::{self, is_loopback_base_url, AiBackendKind, AiProvider};
use crate::error::AppError;
use crate::jobs::model::JobRecord;
use crate::state::AppState;
use crate::upload::validate_magic_bytes;

use super::md_to_pdf::{
    render_typst_document, run_md_to_pdf_job, suggested_pdf_filename, validate_md_to_pdf_request,
    MdPdfEngine, MdToPdfPreviewResponse, MdToPdfRequest,
};
use super::pdf_to_docx::{
    probe_docs_capabilities, run_ai_structure_pdf_job, run_libreoffice_convert_job,
    validate_docx_zip_bytes, AiStructureOutput, DocsCapabilities, PdfConvertMode,
    StructureValidationReport, DOCS_INSTALL_HINT, DOCX_MIME, MAX_DOC_UPLOAD_BYTES,
};

pub async fn get_capabilities(State(state): State<AppState>) -> Json<DocsCapabilities> {
    Json(probe_docs_capabilities(&state.db).await)
}

pub async fn get_job_validation_report(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<StructureValidationReport>, AppError> {
    let (output_path, _filename, _mime) = state.jobs.resolve_download(&job_id).await?;
    let work_dir = output_path
        .parent()
        .ok_or_else(|| AppError::NotFound("validation report unavailable".to_string()))?;

    let report_path = work_dir.join("validation_report.json");
    let raw = match tokio::fs::read(&report_path).await {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Err(AppError::NotFound(
                "no AI validation report exists for this job".to_string(),
            ));
        }
        Err(err) => return Err(AppError::Io(err)),
    };

    let report: StructureValidationReport = serde_json::from_slice(&raw)
        .map_err(|err| AppError::Internal(format!("corrupt validation report JSON: {err}")))?;
    Ok(Json(report))
}

struct ParsedDocUpload {
    fields: HashMap<String, String>,
    filename: String,
    bytes: Vec<u8>,
}

async fn parse_doc_multipart(
    mut multipart: Multipart,
    allowed_mimes: &[&str],
) -> Result<ParsedDocUpload, AppError> {
    let mut fields: HashMap<String, String> = HashMap::new();
    let mut uploaded: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("invalid multipart payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || field.file_name().is_some() {
            if uploaded.is_some() {
                return Err(AppError::Validation(
                    "upload exactly one document file per job".to_string(),
                ));
            }
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "document.bin".to_string());
            let bytes = field.bytes().await.map_err(|err| {
                AppError::Validation(format!("failed reading uploaded file: {err}"))
            })?;
            if bytes.len() > MAX_DOC_UPLOAD_BYTES {
                return Err(AppError::Validation(format!(
                    "document exceeds {} MiB limit",
                    MAX_DOC_UPLOAD_BYTES / (1024 * 1024)
                )));
            }
            let raw = bytes.to_vec();
            validate_magic_bytes(&raw, allowed_mimes)?;
            uploaded = Some((filename, raw));
        } else {
            let text = field
                .text()
                .await
                .map_err(|err| AppError::Validation(format!("invalid field '{name}': {err}")))?;
            fields.insert(name, text);
        }
    }

    let (filename, bytes) = uploaded.ok_or_else(|| {
        AppError::Validation("upload a PDF or DOCX file in the 'file' field".to_string())
    })?;

    Ok(ParsedDocUpload {
        fields,
        filename,
        bytes,
    })
}

pub async fn pdf_to_docx(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<JobRecord>, AppError> {
    let upload = parse_doc_multipart(multipart, &["application/pdf"]).await?;
    let mode = PdfConvertMode::from_form_str(
        upload
            .fields
            .get("mode")
            .map(String::as_str)
            .unwrap_or("layout"),
    )?;
    let output_format = AiStructureOutput::from_form_str(
        upload
            .fields
            .get("output_format")
            .map(String::as_str)
            .unwrap_or("docx"),
    )?;

    let caps = probe_docs_capabilities(&state.db).await;

    match mode {
        PdfConvertMode::Layout => {
            if !caps.soffice_available {
                return Err(AppError::External(format!(
                    "LibreOffice (soffice) is not installed on PATH. Install with: {DOCS_INSTALL_HINT}"
                )));
            }

            let title = format!("PDF -> DOCX (Layout): {}", upload.filename);
            let summary = serde_json::json!({
                "filename": upload.filename,
                "mode": "layout",
            });
            let orig_name = upload.filename;
            let bytes = upload.bytes;

            let record = state
                .jobs
                .submit("pdf_to_docx_layout", &title, summary, move |ctx| {
                    run_libreoffice_convert_job(ctx, orig_name, "pdf", "docx", DOCX_MIME, bytes)
                })
                .await?;
            Ok(Json(record))
        }
        PdfConvertMode::AiStructure => {
            let ai_settings = ai::repo::get_settings(&state.db).await?;
            let provider = match ai_settings.active_backend {
                AiBackendKind::None => {
                    return Err(AppError::Validation(
                        "AI Layer is currently Disabled. Enable OpenAI-Compatible API or Antigravity CLI in AI Settings before using AI Structure mode.".to_string(),
                    ));
                }
                AiBackendKind::OpenaiCompat => {
                    let api_key = state.secrets.get_secret().await?;
                    if api_key.is_none() && !is_loopback_base_url(&ai_settings.base_url) {
                        return Err(AppError::Validation(
                            "Save an API key in Windows Credential Manager (AI Settings) before running AI Structure mode.".to_string(),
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

            if output_format == AiStructureOutput::Docx && !caps.pandoc_available {
                return Err(AppError::External(format!(
                    "pandoc is required for AI Structure DOCX assembly and was not found on PATH. Choose Validated Markdown output or install with: {DOCS_INSTALL_HINT}"
                )));
            }

            let out_label = match output_format {
                AiStructureOutput::Docx => "DOCX",
                AiStructureOutput::Markdown => "Markdown",
            };
            let title = format!("PDF -> {out_label} (AI Structure): {}", upload.filename);
            let summary = serde_json::json!({
                "filename": upload.filename,
                "mode": "ai_structure",
                "output_format": output_format,
            });
            let orig_name = upload.filename;
            let bytes = upload.bytes;
            let http = state.http.clone();

            let record = state
                .jobs
                .submit("pdf_to_docx_ai", &title, summary, move |ctx| {
                    run_ai_structure_pdf_job(ctx, http, provider, orig_name, bytes, output_format)
                })
                .await?;
            Ok(Json(record))
        }
    }
}

pub async fn docx_to_pdf(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<JobRecord>, AppError> {
    let upload = parse_doc_multipart(multipart, &["application/zip"]).await?;
    validate_docx_zip_bytes(&upload.bytes)?;

    let caps = probe_docs_capabilities(&state.db).await;
    if !caps.soffice_available {
        return Err(AppError::External(format!(
            "LibreOffice (soffice) is not installed on PATH. Install with: {DOCS_INSTALL_HINT}"
        )));
    }

    let title = format!("DOCX -> PDF: {}", upload.filename);
    let summary = serde_json::json!({
        "filename": upload.filename,
    });
    let orig_name = upload.filename;
    let bytes = upload.bytes;

    let record = state
        .jobs
        .submit("docx_to_pdf", &title, summary, move |ctx| {
            run_libreoffice_convert_job(ctx, orig_name, "docx", "pdf", "application/pdf", bytes)
        })
        .await?;

    Ok(Json(record))
}

pub async fn preview_md_to_pdf(
    Json(req): Json<MdToPdfRequest>,
) -> Result<Json<MdToPdfPreviewResponse>, AppError> {
    validate_md_to_pdf_request(&req)?;
    let typst_source = render_typst_document(&req);
    let suggested_filename = suggested_pdf_filename(req.title.as_deref(), req.template);
    Ok(Json(MdToPdfPreviewResponse {
        typst_source,
        template: req.template,
        engine: req.engine,
        suggested_filename,
        byte_length: req.markdown.len(),
    }))
}

pub async fn md_to_pdf(
    State(state): State<AppState>,
    Json(req): Json<MdToPdfRequest>,
) -> Result<Json<JobRecord>, AppError> {
    validate_md_to_pdf_request(&req)?;

    let caps = probe_docs_capabilities(&state.db).await;
    match req.engine {
        MdPdfEngine::Typst if !caps.typst_available => {
            return Err(AppError::External(format!(
                "Typst is not installed on PATH. Install with: {DOCS_INSTALL_HINT}"
            )));
        }
        MdPdfEngine::Pandoc if !caps.pandoc_available => {
            return Err(AppError::External(format!(
                "Pandoc is not installed on PATH. Install with: {DOCS_INSTALL_HINT}"
            )));
        }
        _ => {}
    }

    let suggested = suggested_pdf_filename(req.title.as_deref(), req.template);
    let title = format!(
        "Markdown -> PDF ({}, {}): {}",
        req.template.label(),
        req.engine.as_str(),
        suggested
    );
    let summary = serde_json::json!({
        "template": req.template,
        "engine": req.engine,
        "filename": suggested,
        "bytes": req.markdown.len(),
    });
    let typst_available = caps.typst_available;

    let record = state
        .jobs
        .submit("md_to_pdf", &title, summary, move |ctx| {
            run_md_to_pdf_job(ctx, req, typst_available)
        })
        .await?;

    Ok(Json(record))
}
