use lopdf::Document;

use crate::error::MarkitdownError;
use crate::html::normalize_blank_lines;

const LOW_TEXT_AVG_CHARS_PER_PAGE: usize = 20;

pub struct PdfMarkdownOutput {
    pub markdown: String,
    pub warnings: Vec<String>,
    pub low_text_pdf: bool,
}

pub fn pdf_to_markdown(
    bytes: &[u8],
    max_pages: usize,
) -> Result<PdfMarkdownOutput, MarkitdownError> {
    let doc = Document::load_mem(bytes)
        .map_err(|err| MarkitdownError::ParseFailed(format!("PDF load error: {err}")))?;

    let all_pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    if all_pages.is_empty() {
        return Err(MarkitdownError::ParseFailed(
            "PDF contains zero readable pages.".to_string(),
        ));
    }

    let mut warnings = Vec::new();
    let total_pages = all_pages.len();
    let selected_pages: Vec<u32> = all_pages.into_iter().take(max_pages).collect();
    if total_pages > selected_pages.len() {
        warnings.push(format!(
            "PDF truncated at {max_pages} of {total_pages} pages."
        ));
    }

    let mut page_sections = Vec::with_capacity(selected_pages.len());
    let mut total_chars = 0usize;

    for &page_num in &selected_pages {
        let extracted = doc.extract_text(&[page_num]).unwrap_or_default();
        let cleaned = normalize_blank_lines(&extracted);
        total_chars += cleaned.chars().filter(|c| !c.is_whitespace()).count();

        if selected_pages.len() == 1 {
            if !cleaned.is_empty() {
                page_sections.push(cleaned);
            }
        } else if cleaned.is_empty() {
            page_sections.push(format!(
                "## Page {page_num}\n\n_No extractable text layer on this page._"
            ));
        } else {
            page_sections.push(format!("## Page {page_num}\n\n{cleaned}"));
        }
    }

    let avg_chars = total_chars / selected_pages.len().max(1);
    let low_text_pdf = avg_chars < LOW_TEXT_AVG_CHARS_PER_PAGE;
    if low_text_pdf {
        warnings.push(
            "Extracted PDF text is very sparse (scanned or image-only PDF). Enable opt-in AI cleanup or use PDF -> DOCX AI Structure mode."
                .to_string(),
        );
    }

    Ok(PdfMarkdownOutput {
        markdown: normalize_blank_lines(&page_sections.join("\n\n")),
        warnings,
        low_text_pdf,
    })
}
