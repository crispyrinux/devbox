pub mod docx;
pub mod error;
pub mod excel;
pub mod fixtures;
pub mod html;
pub mod pdf;

use std::io::{Cursor, Read};
use std::path::Path;
use std::time::Instant;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::docx::docx_to_markdown;
use crate::error::MarkitdownError;
use crate::excel::{csv_to_markdown, excel_to_markdown};
use crate::html::{html_to_markdown, normalize_blank_lines};
use crate::pdf::pdf_to_markdown;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentFormat {
    Html,
    Xlsx,
    Xls,
    Docx,
    Pdf,
    Csv,
    Text,
}

impl DocumentFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Xlsx => "xlsx",
            Self::Xls => "xls",
            Self::Docx => "docx",
            Self::Pdf => "pdf",
            Self::Csv => "csv",
            Self::Text => "text",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConvertOptions {
    pub max_excel_rows_per_sheet: usize,
    pub max_pdf_pages: usize,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            max_excel_rows_per_sheet: 5_000,
            max_pdf_pages: 200,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertResult {
    pub filename: String,
    pub format: DocumentFormat,
    pub markdown: String,
    pub char_count: usize,
    pub warnings: Vec<String>,
    pub low_text_pdf: bool,
}

#[derive(Debug, Clone)]
pub struct BatchInput {
    pub filename: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchItemOutcome {
    pub filename: String,
    pub ok: bool,
    pub result: Option<ConvertResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchSummary {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub duration_ms: u64,
    pub items: Vec<BatchItemOutcome>,
}

pub fn detect_format(filename: &str, bytes: &[u8]) -> Result<DocumentFormat, MarkitdownError> {
    if bytes.is_empty() {
        return Err(MarkitdownError::ParseFailed(
            "document file is empty".to_string(),
        ));
    }

    if bytes.starts_with(b"%PDF-") {
        return Ok(DocumentFormat::Pdf);
    }

    // Legacy OLE2 compound document (e.g. .xls)
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return Ok(DocumentFormat::Xls);
    }

    // ZIP container: distinguish DOCX vs XLSX vs generic ZIP
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        if let Ok(mut archive) = ZipArchive::new(Cursor::new(bytes)) {
            if archive.by_name("word/document.xml").is_ok() {
                return Ok(DocumentFormat::Docx);
            }
            if archive.by_name("xl/workbook.xml").is_ok() {
                return Ok(DocumentFormat::Xlsx);
            }
        }
        return Err(MarkitdownError::UnsupportedFormat(
            "ZIP container is neither a valid DOCX nor XLSX workbook".to_string(),
        ));
    }

    // Reject obvious binary files (images, executables, etc.)
    if let Some(kind) = infer::get(bytes) {
        let mime = kind.mime_type();
        if mime != "text/html" && mime != "text/xml" && mime != "application/xml" {
            return Err(MarkitdownError::UnsupportedFormat(format!(
                "binary type '{mime}' is not supported by markitdown-rs"
            )));
        }
    }

    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "html" | "htm" => Ok(DocumentFormat::Html),
        "csv" => Ok(DocumentFormat::Csv),
        "txt" | "md" | "markdown" => Ok(DocumentFormat::Text),
        _ => {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
            if head.contains("<html") || head.contains("<!doctype html") || head.contains("<body") {
                Ok(DocumentFormat::Html)
            } else if std::str::from_utf8(bytes).is_ok() {
                Ok(DocumentFormat::Text)
            } else {
                Err(MarkitdownError::UnsupportedFormat(format!(
                    "could not determine format for '{filename}'"
                )))
            }
        }
    }
}

pub fn convert_bytes(
    filename: &str,
    bytes: &[u8],
    opts: &ConvertOptions,
) -> Result<ConvertResult, MarkitdownError> {
    let format = detect_format(filename, bytes)?;
    let (markdown, warnings, low_text_pdf) = match format {
        DocumentFormat::Html => (html_to_markdown(bytes)?, Vec::new(), false),
        DocumentFormat::Xlsx | DocumentFormat::Xls => {
            let (md, warns) = excel_to_markdown(bytes, opts.max_excel_rows_per_sheet)?;
            (md, warns, false)
        }
        DocumentFormat::Docx => (docx_to_markdown(bytes)?, Vec::new(), false),
        DocumentFormat::Pdf => {
            let pdf_out = pdf_to_markdown(bytes, opts.max_pdf_pages)?;
            (pdf_out.markdown, pdf_out.warnings, pdf_out.low_text_pdf)
        }
        DocumentFormat::Csv => {
            let (md, warns) = csv_to_markdown(bytes, opts.max_excel_rows_per_sheet);
            (md, warns, false)
        }
        DocumentFormat::Text => (
            normalize_blank_lines(&String::from_utf8_lossy(bytes)),
            Vec::new(),
            false,
        ),
    };

    let char_count = markdown.chars().count();
    Ok(ConvertResult {
        filename: filename.to_string(),
        format,
        markdown,
        char_count,
        warnings,
        low_text_pdf,
    })
}

fn convert_one_outcome(input: &BatchInput, opts: &ConvertOptions) -> BatchItemOutcome {
    match convert_bytes(&input.filename, &input.bytes, opts) {
        Ok(result) => BatchItemOutcome {
            filename: input.filename.clone(),
            ok: true,
            result: Some(result),
            error: None,
        },
        Err(err) => BatchItemOutcome {
            filename: input.filename.clone(),
            ok: false,
            result: None,
            error: Some(err.to_string()),
        },
    }
}

pub fn convert_batch_parallel(inputs: &[BatchInput], opts: &ConvertOptions) -> BatchSummary {
    let started = Instant::now();
    let items: Vec<BatchItemOutcome> = inputs
        .par_iter()
        .map(|input| convert_one_outcome(input, opts))
        .collect();
    summarize_outcomes(items, started)
}

pub fn convert_batch_sequential(inputs: &[BatchInput], opts: &ConvertOptions) -> BatchSummary {
    let started = Instant::now();
    let items: Vec<BatchItemOutcome> = inputs
        .iter()
        .map(|input| convert_one_outcome(input, opts))
        .collect();
    summarize_outcomes(items, started)
}

fn summarize_outcomes(items: Vec<BatchItemOutcome>, started: Instant) -> BatchSummary {
    let total = items.len();
    let succeeded = items.iter().filter(|i| i.ok).count();
    let failed = total - succeeded;
    let duration_ms = started.elapsed().as_millis() as u64;

    BatchSummary {
        total,
        succeeded,
        failed,
        duration_ms,
        items,
    }
}

pub fn is_plain_zip_bundle(filename: &str, bytes: &[u8]) -> bool {
    let is_zip_ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));
    if !is_zip_ext || !(bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")) {
        return false;
    }
    if let Ok(mut archive) = ZipArchive::new(Cursor::new(bytes)) {
        return archive.by_name("word/document.xml").is_err()
            && archive.by_name("xl/workbook.xml").is_err();
    }
    false
}

pub fn extract_zip_batch_inputs(
    zip_bytes: &[u8],
    max_files: usize,
    max_uncompressed_bytes: usize,
) -> Result<Vec<BatchInput>, MarkitdownError> {
    let mut archive = ZipArchive::new(Cursor::new(zip_bytes))
        .map_err(|err| MarkitdownError::InvalidArchive(format!("invalid ZIP archive: {err}")))?;

    let mut inputs = Vec::new();
    let mut total_bytes = 0usize;

    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|err| MarkitdownError::InvalidArchive(format!("corrupt ZIP entry: {err}")))?;
        if entry.is_dir() {
            continue;
        }

        let raw_name = entry.name().to_string();
        if raw_name.contains("..") || raw_name.starts_with('/') || raw_name.starts_with('\\') {
            return Err(MarkitdownError::InvalidArchive(format!(
                "unsafe path in ZIP entry: '{raw_name}'"
            )));
        }
        if raw_name.starts_with("__MACOSX/") || raw_name.ends_with(".DS_Store") {
            continue;
        }

        if inputs.len() >= max_files {
            return Err(MarkitdownError::LimitExceeded(format!(
                "ZIP archive exceeds maximum of {max_files} files"
            )));
        }

        let remaining = max_uncompressed_bytes.saturating_sub(total_bytes);
        let mut buf = Vec::new();
        let mut limited = entry.take((remaining as u64) + 1);
        limited.read_to_end(&mut buf)?;

        if buf.len() > remaining {
            return Err(MarkitdownError::LimitExceeded(format!(
                "ZIP uncompressed payload exceeds {} MiB limit",
                max_uncompressed_bytes / (1024 * 1024)
            )));
        }
        total_bytes += buf.len();

        let safe_name = Path::new(&raw_name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document")
            .to_string();

        inputs.push(BatchInput {
            filename: safe_name,
            bytes: buf,
        });
    }

    if inputs.is_empty() {
        return Err(MarkitdownError::InvalidArchive(
            "ZIP archive contained no files to convert".to_string(),
        ));
    }

    Ok(inputs)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    use super::*;
    use crate::fixtures::{
        generate_mixed_corpus, sample_docx_bytes, sample_html_bytes, sample_pdf_bytes,
        sample_xlsx_bytes,
    };

    #[test]
    fn converts_html_docx_xlsx_pdf_and_csv() {
        let opts = ConvertOptions::default();

        let html_res = convert_bytes("report.html", &sample_html_bytes(1), &opts).expect("html");
        assert_eq!(html_res.format, DocumentFormat::Html);
        assert!(html_res.markdown.contains("DevBox Quarterly Report 1"));
        assert!(!html_res.markdown.contains("skip me"));

        let docx_res = convert_bytes("spec.docx", &sample_docx_bytes(2), &opts).expect("docx");
        assert_eq!(docx_res.format, DocumentFormat::Docx);
        assert!(docx_res.markdown.contains("# Architecture Spec 2"));
        assert!(docx_res.markdown.contains("**markitdown-rs**"));
        assert!(docx_res.markdown.contains("- Deterministic XML parsing"));
        assert!(docx_res.markdown.contains("| Module | Status |"));

        let xlsx_res = convert_bytes("metrics.xlsx", &sample_xlsx_bytes(3), &opts).expect("xlsx");
        assert_eq!(xlsx_res.format, DocumentFormat::Xlsx);
        assert!(xlsx_res.markdown.contains("## Metrics"));
        assert!(xlsx_res.markdown.contains("| Batch 3 | 103 |"));

        let pdf_res = convert_bytes(
            "brief.pdf",
            &sample_pdf_bytes("Pure Rust PDF conversion benchmark text layer"),
            &opts,
        )
        .expect("pdf");
        assert_eq!(pdf_res.format, DocumentFormat::Pdf);
        assert!(pdf_res.markdown.contains("Pure Rust PDF conversion"));
        assert!(!pdf_res.low_text_pdf);

        let scanned_pdf = convert_bytes("scan.pdf", &sample_pdf_bytes(""), &opts).expect("scan");
        assert!(scanned_pdf.low_text_pdf);
        assert!(!scanned_pdf.warnings.is_empty());

        let csv_res = convert_bytes("data.csv", b"Name,Score\nRust,99\n", &opts).expect("csv");
        assert_eq!(csv_res.format, DocumentFormat::Csv);
        assert!(csv_res.markdown.contains("| Rust | 99 |"));
    }

    #[test]
    fn parallel_batch_matches_sequential_batch_outputs() {
        let corpus = generate_mixed_corpus(20);
        let opts = ConvertOptions::default();

        let seq = convert_batch_sequential(&corpus, &opts);
        let par = convert_batch_parallel(&corpus, &opts);

        assert_eq!(seq.total, 20);
        assert_eq!(seq.succeeded, 20);
        assert_eq!(par.succeeded, 20);
        for (s, p) in seq.items.iter().zip(par.items.iter()) {
            assert_eq!(s.filename, p.filename);
            assert_eq!(
                s.result.as_ref().map(|r| &r.markdown),
                p.result.as_ref().map(|r| &r.markdown)
            );
        }
    }

    #[test]
    fn zip_batch_extractor_unpacks_valid_files_and_blocks_zip_slip() {
        let mut ok_cur = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut ok_cur);
            zw.start_file("folder/page.html", SimpleFileOptions::default())
                .expect("start html");
            zw.write_all(&sample_html_bytes(7)).expect("write html");
            zw.finish().expect("finish");
        }
        let ok_bytes = ok_cur.into_inner();
        assert!(is_plain_zip_bundle("docs.zip", &ok_bytes));
        let extracted = extract_zip_batch_inputs(&ok_bytes, 50, 10 * 1024 * 1024).expect("extract");
        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].filename, "page.html");

        let mut bad_cur = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut bad_cur);
            zw.start_file("../evil.html", SimpleFileOptions::default())
                .expect("start evil");
            zw.write_all(b"<h1>x</h1>").expect("write evil");
            zw.finish().expect("finish evil");
        }
        assert!(matches!(
            extract_zip_batch_inputs(&bad_cur.into_inner(), 50, 10 * 1024 * 1024),
            Err(MarkitdownError::InvalidArchive(_))
        ));
    }
}
