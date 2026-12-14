use std::collections::HashMap;
use std::io::ErrorKind;

use axum::extract::{Multipart, Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use markitdown_rs::{
    convert_batch_parallel, extract_zip_batch_inputs, is_plain_zip_bundle, BatchInput,
    ConvertOptions, DocumentFormat,
};

use crate::ai::agy_cli::AgyCliConfig;
use crate::ai::openai_compat::OpenAiConfig;
use crate::ai::{
    self, is_loopback_base_url, AiBackendKind, AiMessage, AiProvider, AiRequest, AiRole,
};
use crate::error::AppError;
use crate::jobs::model::JobRecord;
use crate::state::AppState;
use crate::system::cli_paths::resolve_cli;
use crate::system::probe::probe_resolved_version;
use crate::upload::validate_magic_bytes;

use super::markitdown::{
    convert_batch_via_python_cli, resolve_markitdown_download, save_markitdown_outputs,
    truncate_preview, MarkitdownBatchResponse, MarkitdownItemResponse, MAX_AI_REFINE_PDFS,
    MAX_MARKITDOWN_DIRECT_FILES, MAX_MARKITDOWN_UPLOAD_BYTES, MAX_MARKITDOWN_ZIP_FILES,
};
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

pub async fn convert_markitdown_batch(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<MarkitdownBatchResponse>, AppError> {
    let mut raw_files: Vec<BatchInput> = Vec::new();
    let mut total_bytes = 0usize;
    let mut use_ai_pdf_cleanup = false;
    let mut engine = "rust".to_string();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("invalid multipart payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || name == "files" || field.file_name().is_some() {
            if raw_files.len() >= MAX_MARKITDOWN_DIRECT_FILES {
                return Err(AppError::Validation(format!(
                    "upload at most {MAX_MARKITDOWN_DIRECT_FILES} files per request (or upload a .zip bundle up to {MAX_MARKITDOWN_ZIP_FILES} files)"
                )));
            }
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "document.txt".to_string());
            let bytes = field.bytes().await.map_err(|err| {
                AppError::Validation(format!("failed reading uploaded file '{filename}': {err}"))
            })?;
            total_bytes = total_bytes.saturating_add(bytes.len());
            if total_bytes > MAX_MARKITDOWN_UPLOAD_BYTES {
                return Err(AppError::Validation(format!(
                    "total upload exceeds {} MiB limit",
                    MAX_MARKITDOWN_UPLOAD_BYTES / (1024 * 1024)
                )));
            }
            raw_files.push(BatchInput {
                filename,
                bytes: bytes.to_vec(),
            });
        } else if name == "use_ai_pdf_cleanup" {
            let val = field.text().await.unwrap_or_default();
            let lower = val.trim().to_ascii_lowercase();
            use_ai_pdf_cleanup = lower == "true" || lower == "1" || lower == "yes";
        } else if name == "engine" {
            let val = field.text().await.unwrap_or_default();
            let lower = val.trim().to_ascii_lowercase();
            if lower == "python" || lower == "rust" {
                engine = lower;
            } else if !lower.is_empty() {
                return Err(AppError::Validation(format!(
                    "unsupported markitdown engine '{lower}'; expected 'rust' or 'python'"
                )));
            }
        }
    }

    if raw_files.is_empty() {
        return Err(AppError::Validation(
            "upload at least one HTML, Excel, DOCX, PDF, PPTX, CSV, text, or ZIP document"
                .to_string(),
        ));
    }

    let expanded = tokio::task::spawn_blocking(move || -> Result<Vec<BatchInput>, AppError> {
        let mut out: Vec<BatchInput> = Vec::new();
        for item in raw_files {
            if is_plain_zip_bundle(&item.filename, &item.bytes) {
                let remaining_slots = MAX_MARKITDOWN_ZIP_FILES.saturating_sub(out.len());
                if remaining_slots == 0 {
                    return Err(AppError::Validation(format!(
                        "batch exceeds maximum of {MAX_MARKITDOWN_ZIP_FILES} extracted files"
                    )));
                }
                let inner = extract_zip_batch_inputs(
                    &item.bytes,
                    remaining_slots,
                    MAX_MARKITDOWN_UPLOAD_BYTES,
                )
                .map_err(|err| AppError::Validation(err.to_string()))?;
                out.extend(inner);
            } else {
                out.push(item);
            }
        }
        Ok(out)
    })
    .await
    .map_err(|err| AppError::Internal(format!("markitdown unpack panicked: {err}")))??;

    let summary = if engine == "python" {
        let py_cmd = resolve_cli(&state.db, "markitdown").await;
        if probe_resolved_version(&py_cmd, &["--version"])
            .await
            .is_none()
        {
            return Err(AppError::External(
                "Python markitdown CLI is not detected. Configure your local clone path (e.g. C:\\Kuliah\\Github\\markitdown) in System & Tools."
                    .to_string(),
            ));
        }
        convert_batch_via_python_cli(&py_cmd, &state.temp, &expanded).await?
    } else {
        tokio::task::spawn_blocking(move || {
            convert_batch_parallel(&expanded, &ConvertOptions::default())
        })
        .await
        .map_err(|err| AppError::Internal(format!("markitdown worker panicked: {err}")))?
    };

    let mut outcomes = summary.items;
    let mut ai_warning: Option<String> = None;
    let mut refined_flags = vec![false; outcomes.len()];

    if use_ai_pdf_cleanup {
        let ai_settings = ai::repo::get_settings(&state.db).await?;
        let provider_opt: Result<Option<AiProvider>, String> = match ai_settings.active_backend {
            AiBackendKind::None => Ok(None),
            AiBackendKind::OpenaiCompat => {
                let api_key = state.secrets.get_secret().await?;
                if api_key.is_none() && !is_loopback_base_url(&ai_settings.base_url) {
                    Err("Save an API key in AI Settings (#ai) to use optional PDF Markdown cleanup.".to_string())
                } else {
                    Ok(Some(AiProvider::OpenAiCompat(OpenAiConfig {
                        base_url: ai_settings.base_url,
                        model: ai_settings.model,
                        api_key,
                    })))
                }
            }
            AiBackendKind::AgyCli => Ok(Some(AiProvider::AgyCli(AgyCliConfig {
                binary: "agy".to_string(),
                model: if ai_settings.model.trim().is_empty() {
                    None
                } else {
                    Some(ai_settings.model)
                },
                timeout_secs: 45,
            }))),
        };

        match provider_opt {
            Ok(None) => {
                ai_warning = Some(
                    "AI Layer is disabled. Pure-Rust Markdown output returned without AI cleanup."
                        .to_string(),
                );
            }
            Err(msg) => {
                ai_warning = Some(msg);
            }
            Ok(Some(provider)) => {
                let mut refined_count = 0usize;
                for (idx, outcome) in outcomes.iter_mut().enumerate() {
                    if refined_count >= MAX_AI_REFINE_PDFS {
                        break;
                    }
                    let Some(res) = outcome.result.as_mut() else {
                        continue;
                    };
                    if res.format != DocumentFormat::Pdf || res.markdown.trim().is_empty() {
                        continue;
                    }
                    refined_count += 1;
                    let req = AiRequest {
                        messages: vec![
                            AiMessage {
                                role: AiRole::System,
                                content: "Clean and structure extracted PDF text into valid Markdown headings, paragraphs, and lists without inventing facts. Return only Markdown.".to_string(),
                            },
                            AiMessage {
                                role: AiRole::User,
                                content: res.markdown.chars().take(12_000).collect(),
                            },
                        ],
                        max_tokens: Some(2048),
                        temperature: Some(0.1),
                    };
                    match provider.complete(&state.http, &req).await {
                        Ok(ai_resp) if !ai_resp.content.trim().is_empty() => {
                            res.markdown = ai_resp.content.trim().to_string();
                            res.char_count = res.markdown.chars().count();
                            refined_flags[idx] = true;
                        }
                        Ok(_) => {}
                        Err(err) => {
                            ai_warning =
                                Some(format!("AI cleanup skipped for at least one PDF: {err}"));
                        }
                    }
                }
            }
        }
    }

    let temp_dir = state.temp.root().to_path_buf();
    let (batch_id, is_zip, download_filename, download_url) =
        save_markitdown_outputs(&temp_dir, &outcomes)?;

    let items: Vec<MarkitdownItemResponse> = outcomes
        .into_iter()
        .enumerate()
        .map(|(idx, outcome)| match outcome.result {
            Some(res) => {
                let (markdown_preview, truncated_preview) = truncate_preview(&res.markdown);
                MarkitdownItemResponse {
                    filename: res.filename,
                    format: Some(res.format.as_str().to_string()),
                    ok: true,
                    markdown_preview,
                    truncated_preview,
                    char_count: res.char_count,
                    low_text_pdf: res.low_text_pdf,
                    ai_refined: refined_flags[idx],
                    warnings: res.warnings,
                    error: None,
                }
            }
            None => MarkitdownItemResponse {
                filename: outcome.filename,
                format: None,
                ok: false,
                markdown_preview: String::new(),
                truncated_preview: false,
                char_count: 0,
                low_text_pdf: false,
                ai_refined: false,
                warnings: Vec::new(),
                error: outcome.error,
            },
        })
        .collect();

    Ok(Json(MarkitdownBatchResponse {
        batch_id,
        total: summary.total,
        succeeded: summary.succeeded,
        failed: summary.failed,
        duration_ms: summary.duration_ms,
        is_zip,
        download_filename,
        download_url,
        ai_warning,
        items,
    }))
}

pub async fn download_markitdown_output(
    State(state): State<AppState>,
    Path(batch_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let temp_dir = state.temp.root().to_path_buf();
    let (path, filename, mime) = resolve_markitdown_download(&temp_dir, &batch_id)?;
    let bytes = tokio::fs::read(&path).await?;

    let content_type = HeaderValue::from_str(mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition_str = format!("attachment; filename=\"{filename}\"");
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
