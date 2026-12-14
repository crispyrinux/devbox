use htmd::HtmlToMarkdown;

use crate::error::MarkitdownError;

pub fn html_to_markdown(bytes: &[u8]) -> Result<String, MarkitdownError> {
    let html = String::from_utf8_lossy(bytes);
    let converter = HtmlToMarkdown::builder()
        .skip_tags(vec!["script", "style", "noscript", "template"])
        .build();

    let raw = converter
        .convert(&html)
        .map_err(|err| MarkitdownError::ParseFailed(format!("HTML conversion error: {err}")))?;

    Ok(normalize_blank_lines(&raw))
}

pub(crate) fn normalize_blank_lines(input: &str) -> String {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len());
    let mut consecutive_blank = 0usize;

    for line in normalized.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.is_empty() {
            consecutive_blank += 1;
            if consecutive_blank <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            consecutive_blank = 0;
            out.push_str(trimmed_end);
            out.push('\n');
        }
    }

    out.trim().to_string()
}
