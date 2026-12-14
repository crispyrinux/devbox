use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use markitdown_rs::{BatchInput, BatchItemOutcome, BatchSummary, ConvertResult, DocumentFormat};
use serde::Serialize;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::error::AppError;
use crate::system::cli_paths::ResolvedCommand;
use crate::temp_manager::TempManager;

use super::pdf_to_docx::sanitize_doc_stem;

pub const MAX_MARKITDOWN_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_MARKITDOWN_DIRECT_FILES: usize = 50;
pub const MAX_MARKITDOWN_ZIP_FILES: usize = 200;
pub const MAX_PREVIEW_CHARS: usize = 24_000;
pub const MAX_AI_REFINE_PDFS: usize = 5;
pub const MARKITDOWN_DIR_PREFIX: &str = "devbox_markitdown_";

#[derive(Debug, Clone, Serialize)]
pub struct MarkitdownItemResponse {
    pub filename: String,
    pub format: Option<String>,
    pub ok: bool,
    pub markdown_preview: String,
    pub truncated_preview: bool,
    pub char_count: usize,
    pub low_text_pdf: bool,
    pub ai_refined: bool,
    pub warnings: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkitdownBatchResponse {
    pub batch_id: String,
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub duration_ms: u64,
    pub is_zip: bool,
    pub download_filename: Option<String>,
    pub download_url: Option<String>,
    pub ai_warning: Option<String>,
    pub items: Vec<MarkitdownItemResponse>,
}

pub fn truncate_preview(markdown: &str) -> (String, bool) {
    let mut chars = markdown.chars();
    let preview: String = chars.by_ref().take(MAX_PREVIEW_CHARS).collect();
    let truncated = chars.next().is_some();
    (preview, truncated)
}

fn safe_extension(filename: &str) -> String {
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("bin")
        .to_ascii_lowercase();
    let clean: String = ext
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(12)
        .collect();
    if clean.is_empty() {
        "bin".to_string()
    } else {
        clean
    }
}

pub async fn convert_batch_via_python_cli(
    cmd_spec: &ResolvedCommand,
    temp: &TempManager,
    inputs: &[BatchInput],
) -> Result<BatchSummary, AppError> {
    let started = Instant::now();
    let scoped = temp.create_scoped_dir().await?;
    let mut items = Vec::with_capacity(inputs.len());
    let mut succeeded = 0usize;
    let mut failed = 0usize;

    for (idx, item) in inputs.iter().enumerate() {
        let ext = safe_extension(&item.filename);
        let safe_path = scoped.join(format!("input_{idx}.{ext}"));
        if let Err(err) = tokio::fs::write(&safe_path, &item.bytes).await {
            failed += 1;
            items.push(BatchItemOutcome {
                filename: item.filename.clone(),
                ok: false,
                result: None,
                error: Some(format!("Failed writing temp input: {err}")),
            });
            continue;
        }

        let mut cmd = cmd_spec.to_tokio_command();
        let fut = cmd
            .arg(&safe_path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .output();

        let outcome = match tokio::time::timeout(Duration::from_secs(45), fut).await {
            Ok(Ok(out)) if out.status.success() => {
                let markdown = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let char_count = markdown.chars().count();
                let detected_fmt = match ext.as_str() {
                    "html" | "htm" => DocumentFormat::Html,
                    "xlsx" => DocumentFormat::Xlsx,
                    "xls" => DocumentFormat::Xls,
                    "docx" => DocumentFormat::Docx,
                    "pdf" => DocumentFormat::Pdf,
                    "csv" => DocumentFormat::Csv,
                    _ => DocumentFormat::Text,
                };
                succeeded += 1;
                BatchItemOutcome {
                    filename: item.filename.clone(),
                    ok: true,
                    result: Some(ConvertResult {
                        filename: item.filename.clone(),
                        format: detected_fmt,
                        markdown,
                        char_count,
                        low_text_pdf: false,
                        warnings: vec!["Converted using local Python markitdown CLI".to_string()],
                    }),
                    error: None,
                }
            }
            Ok(Ok(out)) => {
                failed += 1;
                let stderr_snip: String = String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" | ");
                BatchItemOutcome {
                    filename: item.filename.clone(),
                    ok: false,
                    result: None,
                    error: Some(format!(
                        "Python markitdown failed ({}): {}",
                        out.status,
                        if stderr_snip.is_empty() {
                            "conversion error"
                        } else {
                            &stderr_snip
                        }
                    )),
                }
            }
            Ok(Err(err)) => {
                failed += 1;
                BatchItemOutcome {
                    filename: item.filename.clone(),
                    ok: false,
                    result: None,
                    error: Some(format!("Failed running Python markitdown CLI: {err}")),
                }
            }
            Err(_) => {
                failed += 1;
                BatchItemOutcome {
                    filename: item.filename.clone(),
                    ok: false,
                    result: None,
                    error: Some("Python markitdown timed out after 45s.".to_string()),
                }
            }
        };
        items.push(outcome);
    }

    let _ = tokio::fs::remove_dir_all(&scoped).await;

    Ok(BatchSummary {
        total: items.len(),
        succeeded,
        failed,
        duration_ms: started.elapsed().as_millis() as u64,
        items,
    })
}

pub fn save_markitdown_outputs(
    temp_dir: &Path,
    outcomes: &[BatchItemOutcome],
) -> Result<(String, bool, Option<String>, Option<String>), AppError> {
    let batch_id = Uuid::new_v4().to_string();
    let succeeded_items: Vec<&markitdown_rs::ConvertResult> = outcomes
        .iter()
        .filter_map(|item| item.result.as_ref())
        .collect();

    if succeeded_items.is_empty() {
        return Ok((batch_id, false, None, None));
    }

    let scoped_dir = temp_dir.join(format!("{MARKITDOWN_DIR_PREFIX}{batch_id}"));
    std::fs::create_dir_all(&scoped_dir)?;

    if succeeded_items.len() == 1 {
        let only = succeeded_items[0];
        let stem = sanitize_doc_stem(&only.filename, "document");
        let download_filename = format!("{stem}.md");
        let out_path = scoped_dir.join(&download_filename);
        std::fs::write(&out_path, only.markdown.as_bytes())?;
        let download_url = format!("/api/tools/docs/markitdown/download/{batch_id}");
        return Ok((batch_id, false, Some(download_filename), Some(download_url)));
    }

    let download_filename = "devbox-markdown-batch.zip".to_string();
    let zip_path = scoped_dir.join(&download_filename);
    let file = std::fs::File::create(&zip_path)?;
    let mut writer = ZipWriter::new(file);
    let opts = SimpleFileOptions::default();
    let mut used_names: HashSet<String> = HashSet::new();

    for res in succeeded_items {
        let base_stem = sanitize_doc_stem(&res.filename, "document");
        let mut candidate = format!("{base_stem}.md");
        let mut suffix = 2usize;
        while !used_names.insert(candidate.to_ascii_lowercase()) {
            candidate = format!("{base_stem}_{suffix}.md");
            suffix += 1;
        }
        writer
            .start_file(&candidate, opts)
            .map_err(|err| AppError::Internal(format!("failed creating ZIP entry: {err}")))?;
        writer.write_all(res.markdown.as_bytes())?;
    }

    writer
        .finish()
        .map_err(|err| AppError::Internal(format!("failed finalizing Markdown ZIP: {err}")))?;

    let download_url = format!("/api/tools/docs/markitdown/download/{batch_id}");
    Ok((batch_id, true, Some(download_filename), Some(download_url)))
}

pub fn resolve_markitdown_download(
    temp_dir: &Path,
    batch_id: &str,
) -> Result<(PathBuf, String, &'static str), AppError> {
    let parsed_id = Uuid::parse_str(batch_id.trim()).map_err(|_| {
        AppError::Validation("invalid markitdown batch_id (expected UUID)".to_string())
    })?;

    let scoped_dir = temp_dir.join(format!("{MARKITDOWN_DIR_PREFIX}{parsed_id}"));
    if !scoped_dir.is_dir() {
        return Err(AppError::NotFound(
            "Markdown batch output not found or expired.".to_string(),
        ));
    }

    let canonical_root = std::fs::canonicalize(temp_dir)?;
    let mut found: Option<(PathBuf, String)> = None;
    for entry_res in std::fs::read_dir(&scoped_dir)? {
        let entry = entry_res?;
        let path = entry.path();
        if path.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            found = Some((path, name));
            break;
        }
    }

    let (path, filename) = found.ok_or_else(|| {
        AppError::NotFound("Markdown batch output file is unavailable.".to_string())
    })?;

    let canonical_file = std::fs::canonicalize(&path)?;
    if !canonical_file.starts_with(&canonical_root) {
        return Err(AppError::Validation(
            "output path escaped temporary workspace".to_string(),
        ));
    }

    let mime = if filename.ends_with(".zip") {
        "application/zip"
    } else {
        "text/markdown; charset=utf-8"
    };
    Ok((canonical_file, filename, mime))
}
