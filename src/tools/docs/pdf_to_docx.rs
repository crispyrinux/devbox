use std::collections::HashSet;
use std::io::Cursor;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use lopdf::Document;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::process::Command;
use url::Url;
use zip::ZipArchive;

use crate::ai::{self, AiMessage, AiProvider, AiRequest, AiRole};
use crate::error::AppError;
use crate::jobs::model::JobOutput;
use crate::jobs::runner::JobContext;
use crate::system::cli_paths::resolve_cli;
use crate::system::probe::probe_resolved_version;

pub const DOCS_INSTALL_HINT: &str =
    "winget install TheDocumentFoundation.LibreOffice JohnMacFarlane.Pandoc Typst.Typst";
pub const MAX_DOC_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_AI_STRUCTURE_PAGES: usize = 20;
pub const HIGH_DEVIATION_RECALL_THRESHOLD: f32 = 0.70;
pub const DOCX_MIME: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

#[derive(Debug, Clone, Serialize)]
pub struct DocsCapabilities {
    pub soffice_available: bool,
    pub soffice_version: Option<String>,
    pub pandoc_available: bool,
    pub pandoc_version: Option<String>,
    pub typst_available: bool,
    pub typst_version: Option<String>,
    pub markitdown_python_available: bool,
    pub markitdown_python_version: Option<String>,
    pub ai_backend: String,
    pub install_hint: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PdfConvertMode {
    Layout,
    AiStructure,
}

impl PdfConvertMode {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "layout" | "" => Ok(Self::Layout),
            "ai_structure" | "structure" => Ok(Self::AiStructure),
            other => Err(AppError::Validation(format!(
                "unsupported conversion mode '{other}'; expected 'layout' or 'ai_structure'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiStructureOutput {
    Docx,
    Markdown,
}

impl AiStructureOutput {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "docx" | "" => Ok(Self::Docx),
            "markdown" | "md" => Ok(Self::Markdown),
            other => Err(AppError::Validation(format!(
                "unsupported ai_structure output format '{other}'; expected 'docx' or 'markdown'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageValidationItem {
    pub page: u32,
    pub source_tokens: usize,
    pub output_tokens: usize,
    pub recall_pct: f32,
    pub jaccard_pct: f32,
    pub high_deviation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructureValidationReport {
    pub total_pages: usize,
    pub flagged_pages: usize,
    pub avg_recall_pct: f32,
    pub provider: String,
    pub model: String,
    pub pages: Vec<PageValidationItem>,
}

pub fn sanitize_doc_stem(filename: &str, fallback: &str) -> String {
    let raw_stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(fallback);

    let mut clean = String::with_capacity(raw_stem.len().min(64));
    for ch in raw_stem.chars() {
        if clean.len() >= 64 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            clean.push(ch);
        } else if !clean.ends_with('_') {
            clean.push('_');
        }
    }
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn build_libreoffice_convert_args(
    input: &Path,
    out_dir: &Path,
    profile_dir: &Path,
    target_ext: &str,
) -> Result<Vec<String>, AppError> {
    let profile_url = Url::from_file_path(profile_dir).map_err(|()| {
        AppError::Internal(format!(
            "failed to build LibreOffice profile URI for {}",
            profile_dir.display()
        ))
    })?;

    Ok(vec![
        "--headless".to_string(),
        "--norestore".to_string(),
        "--nolockcheck".to_string(),
        format!("-env:UserInstallation={profile_url}"),
        "--convert-to".to_string(),
        target_ext.to_string(),
        "--outdir".to_string(),
        out_dir.to_string_lossy().into_owned(),
        input.to_string_lossy().into_owned(),
    ])
}

pub fn build_pandoc_md_to_docx_args(md_path: &Path, docx_path: &Path) -> Vec<String> {
    vec![
        "--from".to_string(),
        "markdown".to_string(),
        "--to".to_string(),
        "docx".to_string(),
        "--standalone".to_string(),
        "-o".to_string(),
        docx_path.to_string_lossy().into_owned(),
        md_path.to_string_lossy().into_owned(),
    ]
}

pub fn validate_docx_zip_bytes(bytes: &[u8]) -> Result<(), AppError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|err| AppError::Validation(format!("invalid DOCX ZIP structure: {err}")))?;

    let has_document_xml = archive.by_name("word/document.xml").is_ok();
    if !has_document_xml {
        return Err(AppError::Validation(
            "uploaded ZIP is not a valid DOCX document (missing word/document.xml)".to_string(),
        ));
    }
    Ok(())
}

pub fn extract_pdf_pages_text(pdf_bytes: &[u8]) -> Result<Vec<(u32, String)>, AppError> {
    let doc = Document::load_mem(pdf_bytes)
        .map_err(|err| AppError::Validation(format!("failed to parse PDF file: {err}")))?;

    let page_numbers: Vec<u32> = doc.get_pages().keys().copied().collect();
    if page_numbers.is_empty() {
        return Err(AppError::Validation(
            "PDF file contains no pages to extract".to_string(),
        ));
    }

    let mut extracted = Vec::with_capacity(page_numbers.len());
    for page_num in page_numbers {
        let text = doc.extract_text(&[page_num]).unwrap_or_default();
        extracted.push((page_num, text.trim().to_string()));
    }
    Ok(extracted)
}

pub fn compute_page_validation(
    page: u32,
    source_text: &str,
    ai_markdown: &str,
) -> PageValidationItem {
    let src_tokens = normalized_token_set(source_text);
    let out_tokens = normalized_token_set(ai_markdown);
    let source_count = src_tokens.len();
    let output_count = out_tokens.len();

    if source_count == 0 {
        return PageValidationItem {
            page,
            source_tokens: 0,
            output_tokens: output_count,
            recall_pct: 100.0,
            jaccard_pct: if output_count == 0 { 100.0 } else { 0.0 },
            high_deviation: false,
        };
    }

    let intersection = src_tokens.intersection(&out_tokens).count();
    let union = src_tokens.union(&out_tokens).count().max(1);

    let recall = (intersection as f32) / (source_count as f32);
    let jaccard = (intersection as f32) / (union as f32);
    let recall_pct = ((recall * 1000.0).round() / 10.0).clamp(0.0, 100.0);
    let jaccard_pct = ((jaccard * 1000.0).round() / 10.0).clamp(0.0, 100.0);
    let high_deviation = source_count >= 5 && recall < HIGH_DEVIATION_RECALL_THRESHOLD;

    PageValidationItem {
        page,
        source_tokens: source_count,
        output_tokens: output_count,
        recall_pct,
        jaccard_pct,
        high_deviation,
    }
}

fn normalized_token_set(raw: &str) -> HashSet<String> {
    raw.split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .map(|tok| tok.to_ascii_lowercase())
        .collect()
}

pub async fn probe_docs_capabilities(db: &SqlitePool) -> DocsCapabilities {
    let (so_cmd, pa_cmd, ty_cmd, md_cmd) = tokio::join!(
        resolve_cli(db, "soffice"),
        resolve_cli(db, "pandoc"),
        resolve_cli(db, "typst"),
        resolve_cli(db, "markitdown"),
    );

    let ((so_ver, pa_ver, ty_ver, md_ver), ai_res) = tokio::join!(
        async {
            tokio::join!(
                probe_resolved_version(&so_cmd, &["--version"]),
                probe_resolved_version(&pa_cmd, &["--version"]),
                probe_resolved_version(&ty_cmd, &["--version"]),
                probe_resolved_version(&md_cmd, &["--version"]),
            )
        },
        ai::repo::get_settings(db)
    );

    let ai_backend = ai_res
        .map(|s| s.active_backend.as_str().to_string())
        .unwrap_or_else(|_| "none".to_string());

    DocsCapabilities {
        soffice_available: so_ver.is_some(),
        soffice_version: so_ver,
        pandoc_available: pa_ver.is_some(),
        pandoc_version: pa_ver,
        typst_available: ty_ver.is_some(),
        typst_version: ty_ver,
        markitdown_python_available: md_ver.is_some(),
        markitdown_python_version: md_ver,
        ai_backend,
        install_hint: DOCS_INSTALL_HINT,
    }
}

pub async fn run_libreoffice_convert_job(
    ctx: JobContext,
    original_name: String,
    input_ext: &'static str,
    target_ext: &'static str,
    target_mime: &'static str,
    input_bytes: Vec<u8>,
) -> Result<Option<JobOutput>, AppError> {
    ctx.report_progress(
        10,
        format!("Preparing LibreOffice ({target_ext}) conversion..."),
    )
    .await?;

    let input_path = ctx.work_dir.join(format!("input.{input_ext}"));
    tokio::fs::write(&input_path, &input_bytes).await?;
    drop(input_bytes);

    let profile_dir = ctx.work_dir.join("lo-profile");
    tokio::fs::create_dir_all(&profile_dir).await?;

    let args =
        build_libreoffice_convert_args(&input_path, &ctx.work_dir, &profile_dir, target_ext)?;

    ctx.report_progress(35, "Running LibreOffice headless conversion...")
        .await?;

    let mut child = Command::new("soffice")
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| AppError::External(format!("failed to start LibreOffice soffice: {err}")))?;

    let status = tokio::select! {
        _ = ctx.cancel_token.cancelled() => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Ok(None);
        }
        wait_res = tokio::time::timeout(Duration::from_secs(180), child.wait()) => {
            match wait_res {
                Ok(Ok(st)) => st,
                Ok(Err(err)) => {
                    return Err(AppError::External(format!("failed waiting on soffice: {err}")));
                }
                Err(_) => {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    return Err(AppError::External("LibreOffice conversion timed out after 180s".to_string()));
                }
            }
        }
    };

    if ctx.cancel_token.is_cancelled() {
        return Ok(None);
    }
    if !status.success() {
        return Err(AppError::External(format!(
            "LibreOffice headless conversion exited with {status}"
        )));
    }

    let expected_out = ctx.work_dir.join(format!("input.{target_ext}"));
    if !tokio::fs::try_exists(&expected_out).await.unwrap_or(false) {
        return Err(AppError::External(format!(
            "LibreOffice finished but expected output .{target_ext} was not generated"
        )));
    }

    let _ = tokio::fs::remove_file(&input_path).await;
    let _ = tokio::fs::remove_dir_all(&profile_dir).await;

    let stem = sanitize_doc_stem(&original_name, "converted");
    Ok(Some(JobOutput {
        path: expected_out,
        filename: format!("{stem}.{target_ext}"),
        mime: target_mime.to_string(),
    }))
}

pub async fn run_ai_structure_pdf_job(
    ctx: JobContext,
    http: reqwest::Client,
    provider: AiProvider,
    original_name: String,
    pdf_bytes: Vec<u8>,
    output_format: AiStructureOutput,
) -> Result<Option<JobOutput>, AppError> {
    ctx.report_progress(5, "Extracting PDF page text layers...")
        .await?;

    let pages = tokio::task::spawn_blocking(move || extract_pdf_pages_text(&pdf_bytes))
        .await
        .map_err(|err| AppError::Internal(format!("PDF extraction worker panicked: {err}")))??;

    if pages.len() > MAX_AI_STRUCTURE_PAGES {
        return Err(AppError::Validation(format!(
            "PDF has {} pages; AI Structure mode currently limits to {MAX_AI_STRUCTURE_PAGES} pages",
            pages.len()
        )));
    }

    let total_pages = pages.len();
    let mut markdown_sections: Vec<String> = Vec::with_capacity(total_pages);
    let mut validation_pages: Vec<PageValidationItem> = Vec::with_capacity(total_pages);
    let mut provider_name = String::new();
    let mut model_name = String::new();

    for (idx, (page_num, raw_text)) in pages.into_iter().enumerate() {
        if ctx.cancel_token.is_cancelled() {
            return Ok(None);
        }

        let pct = 10 + (((idx + 1) * 75) / total_pages.max(1)).min(75) as u8;
        ctx.report_progress(
            pct,
            format!(
                "Structuring page {page_num} ({}/{total_pages}) via AI...",
                idx + 1
            ),
        )
        .await?;

        let md_page = if raw_text.trim().is_empty() {
            format!("<!-- Page {page_num}: no extractable text layer detected -->")
        } else {
            let ai_req = AiRequest {
                messages: vec![
                    AiMessage {
                        role: AiRole::System,
                        content: "You convert raw PDF page text into clean Markdown preserving headings, lists, and tables. Preserve all original numbers, facts, and terms without adding or omitting content. Output only Markdown.".to_string(),
                    },
                    AiMessage {
                        role: AiRole::User,
                        content: format!("Page {page_num} text:\n\n{raw_text}"),
                    },
                ],
                max_tokens: Some(4096),
                temperature: Some(0.1),
            };

            let res = tokio::select! {
                _ = ctx.cancel_token.cancelled() => return Ok(None),
                done = provider.complete(&http, &ai_req) => done?,
            };
            provider_name = res.provider;
            model_name = res.model;
            res.content
        };

        let val_item = compute_page_validation(page_num, &raw_text, &md_page);
        validation_pages.push(val_item);
        markdown_sections.push(md_page);
    }

    if ctx.cancel_token.is_cancelled() {
        return Ok(None);
    }

    let flagged_pages = validation_pages.iter().filter(|p| p.high_deviation).count();
    let avg_recall_pct = if validation_pages.is_empty() {
        100.0
    } else {
        let sum: f32 = validation_pages.iter().map(|p| p.recall_pct).sum();
        ((sum / validation_pages.len() as f32) * 10.0).round() / 10.0
    };

    let report = StructureValidationReport {
        total_pages,
        flagged_pages,
        avg_recall_pct,
        provider: if provider_name.is_empty() {
            "none".to_string()
        } else {
            provider_name
        },
        model: if model_name.is_empty() {
            "none".to_string()
        } else {
            model_name
        },
        pages: validation_pages,
    };

    let report_json = serde_json::to_vec_pretty(&report)
        .map_err(|err| AppError::Internal(format!("serialize validation report failed: {err}")))?;
    tokio::fs::write(ctx.work_dir.join("validation_report.json"), report_json).await?;

    let md_path = ctx.work_dir.join("structured.md");
    let combined_md = markdown_sections.join("\n\n---\n\n");
    tokio::fs::write(&md_path, combined_md.as_bytes()).await?;

    let stem = sanitize_doc_stem(&original_name, "structured");
    if output_format == AiStructureOutput::Markdown {
        return Ok(Some(JobOutput {
            path: md_path,
            filename: format!("{stem}-structured.md"),
            mime: "text/markdown; charset=utf-8".to_string(),
        }));
    }

    ctx.report_progress(90, "Building DOCX deterministically via pandoc...")
        .await?;

    let docx_path = ctx.work_dir.join("output.docx");
    let pandoc_args = build_pandoc_md_to_docx_args(&md_path, &docx_path);

    let mut child = Command::new("pandoc")
        .args(&pandoc_args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| AppError::External(format!("failed to start pandoc: {err}")))?;

    let status = tokio::select! {
        _ = ctx.cancel_token.cancelled() => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Ok(None);
        }
        wait_res = tokio::time::timeout(Duration::from_secs(90), child.wait()) => {
            match wait_res {
                Ok(Ok(st)) => st,
                Ok(Err(err)) => {
                    return Err(AppError::External(format!("failed waiting on pandoc: {err}")));
                }
                Err(_) => {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    return Err(AppError::External("pandoc DOCX generation timed out after 90s".to_string()));
                }
            }
        }
    };

    if !status.success() {
        return Err(AppError::External(format!(
            "pandoc exited with {status} while generating DOCX"
        )));
    }

    let _ = tokio::fs::remove_file(&md_path).await;
    Ok(Some(JobOutput {
        path: docx_path,
        filename: format!("{stem}-structured.docx"),
        mime: DOCX_MIME.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    pub fn build_minimal_pdf_bytes(text: &str) -> Vec<u8> {
        use lopdf::content::{Content, Operation};
        use lopdf::{dictionary, Object, Stream};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! {
                "F1" => font_id,
            },
        });
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 12.into()]),
                Operation::new("Td", vec![72.into(), 720.into()]),
                Operation::new("Tj", vec![Object::string_literal(text)]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id = doc.add_object(Stream::new(
            dictionary! {},
            content.encode().expect("encode content stream"),
        ));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
            "Resources" => resources_id,
        });
        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        let mut out = Vec::new();
        doc.save_to(&mut out).expect("save minimal pdf");
        out
    }

    #[test]
    fn libreoffice_and_pandoc_arg_builders_format_safe_arguments() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let args = build_libreoffice_convert_args(
            &tmp.path().join("input.pdf"),
            tmp.path(),
            &tmp.path().join("profile"),
            "docx",
        )
        .expect("build libreoffice args");
        assert!(args.contains(&"--headless".to_string()));
        assert!(args
            .iter()
            .any(|a| a.starts_with("-env:UserInstallation=file:///")));
        assert!(args.contains(&"docx".to_string()));

        let pandoc = build_pandoc_md_to_docx_args(Path::new("a.md"), Path::new("b.docx"));
        assert!(pandoc.contains(&"markdown".to_string()));
        assert!(pandoc.contains(&"docx".to_string()));
    }

    #[test]
    fn token_validation_flags_high_deviation_and_passes_faithful_markdown() {
        let src = "Quarterly Revenue Report 2026 grew twenty percent across Southeast Asia";
        let good = "# Quarterly Revenue Report 2026\n\nGrew twenty percent across Southeast Asia.";
        let bad = "# Summary\n\nCompletely unrelated short stub.";

        let ok_res = compute_page_validation(1, src, good);
        assert!(!ok_res.high_deviation);
        assert!(ok_res.recall_pct >= 99.0);

        let flagged = compute_page_validation(1, src, bad);
        assert!(flagged.high_deviation);
        assert!(flagged.recall_pct < 70.0);
    }

    #[test]
    fn validate_docx_zip_bytes_accepts_docx_and_rejects_plain_zip() {
        let mut plain_cursor = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut plain_cursor);
            zw.start_file("hello.txt", SimpleFileOptions::default())
                .expect("start txt");
            zw.write_all(b"hi").expect("write txt");
            zw.finish().expect("finish plain");
        }
        assert!(matches!(
            validate_docx_zip_bytes(&plain_cursor.into_inner()),
            Err(AppError::Validation(_))
        ));

        let mut docx_cursor = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut docx_cursor);
            zw.start_file("word/document.xml", SimpleFileOptions::default())
                .expect("start doc xml");
            zw.write_all(b"<w:document/>").expect("write doc xml");
            zw.finish().expect("finish docx");
        }
        assert!(validate_docx_zip_bytes(&docx_cursor.into_inner()).is_ok());
    }

    #[test]
    fn extract_pdf_pages_text_reads_minimal_pdf_page() {
        let pdf = build_minimal_pdf_bytes("Hello DevBox PDF Structure Mode");
        let pages = extract_pdf_pages_text(&pdf).expect("extract pdf pages");
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].0, 1);
        assert!(pages[0].1.contains("Hello DevBox"));
    }
}
