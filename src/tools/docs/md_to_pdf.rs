use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::process::Command;

use crate::error::AppError;
use crate::jobs::model::JobOutput;
use crate::jobs::runner::JobContext;

use super::pdf_to_docx::sanitize_doc_stem;

pub const MAX_MARKDOWN_BYTES: usize = 512 * 1024;
pub const MAX_META_CHARS: usize = 160;
const PDF_MIME: &str = "application/pdf";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MdPdfTemplate {
    #[default]
    CleanReport,
    Academic,
    MinimalCv,
}

impl MdPdfTemplate {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CleanReport => "clean-report",
            Self::Academic => "academic",
            Self::MinimalCv => "minimal-cv",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::CleanReport => "Clean Report",
            Self::Academic => "Academic",
            Self::MinimalCv => "Minimal CV",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MdPdfEngine {
    #[default]
    Typst,
    Pandoc,
}

impl MdPdfEngine {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Typst => "typst",
            Self::Pandoc => "pandoc",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct MdToPdfRequest {
    pub markdown: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub template: MdPdfTemplate,
    #[serde(default)]
    pub engine: MdPdfEngine,
}

#[derive(Debug, Clone, Serialize)]
pub struct MdToPdfPreviewResponse {
    pub typst_source: String,
    pub template: MdPdfTemplate,
    pub engine: MdPdfEngine,
    pub suggested_filename: String,
    pub byte_length: usize,
}

pub fn validate_md_to_pdf_request(req: &MdToPdfRequest) -> Result<(), AppError> {
    if req.markdown.trim().is_empty() {
        return Err(AppError::Validation(
            "markdown content cannot be empty".to_string(),
        ));
    }
    if req.markdown.len() > MAX_MARKDOWN_BYTES {
        return Err(AppError::Validation(format!(
            "markdown payload exceeds {} KiB limit",
            MAX_MARKDOWN_BYTES / 1024
        )));
    }
    Ok(())
}

pub fn sanitize_metadata_text(raw: Option<&str>) -> Option<String> {
    let raw = raw?;
    let mut cleaned = String::with_capacity(raw.len().min(MAX_META_CHARS));
    for ch in raw.chars() {
        let mapped = match ch {
            '\r' | '\n' | '\t' => ' ',
            c if c.is_control() => continue,
            c => c,
        };
        if cleaned.len() + mapped.len_utf8() > MAX_META_CHARS {
            break;
        }
        cleaned.push(mapped);
    }
    let trimmed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn suggested_pdf_filename(title: Option<&str>, template: MdPdfTemplate) -> String {
    let clean_title = sanitize_metadata_text(title);
    let stem = match clean_title.as_deref() {
        Some(t) => sanitize_doc_stem(t, template.as_str()),
        None => template.as_str().to_string(),
    };
    format!("{stem}.pdf")
}

pub fn escape_typst_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

fn push_escaped_typst_char(out: &mut String, ch: char) {
    match ch {
        '\\' | '#' | '$' | '@' | '<' | '>' | '*' | '_' | '`' | '[' | ']' | '~' | '=' | '/' => {
            out.push('\\');
            out.push(ch);
        }
        '\r' => {}
        _ => out.push(ch),
    }
}

pub fn escape_typst_content(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for ch in s.chars() {
        push_escaped_typst_char(&mut out, ch);
    }
    out
}

fn is_safe_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
}

fn sanitize_code_lang(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+'))
        .take(24)
        .collect()
}

fn max_consecutive_char(text: &str, target: char) -> usize {
    let mut best = 0;
    let mut cur = 0;
    for ch in text.chars() {
        if ch == target {
            cur += 1;
            if cur > best {
                best = cur;
            }
        } else {
            cur = 0;
        }
    }
    best
}

fn parse_link_at(s: &str) -> Option<(&str, &str, usize)> {
    if !s.starts_with('[') {
        return None;
    }
    let close_bracket = s[1..].find(']')? + 1;
    let label = &s[1..close_bracket];
    let after_bracket = &s[close_bracket + 1..];
    if !after_bracket.starts_with('(') {
        return None;
    }
    let close_paren = after_bracket[1..].find(')')? + 1;
    let url = &after_bracket[1..close_paren];
    let consumed = close_bracket + 1 + close_paren + 1;
    Some((label, url, consumed))
}

fn render_inline_typst(input: &str, allow_links: bool) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    let mut i = 0;
    let bytes = input.as_bytes();

    while i < input.len() {
        let rest = &input[i..];

        // Explicit Markdown backslash escape: \* -> escaped char
        if let Some(after_slash) = rest.strip_prefix('\\') {
            if let Some(next_ch) = after_slash.chars().next() {
                if next_ch.is_ascii_punctuation() {
                    push_escaped_typst_char(&mut out, next_ch);
                    i += 1 + next_ch.len_utf8();
                    continue;
                }
            }
        }

        // Inline code: `code` -> #raw("...")
        if let Some(after_tick) = rest.strip_prefix('`') {
            if let Some(end_rel) = after_tick.find('`') {
                let code = &after_tick[..end_rel];
                if !code.is_empty() && !code.contains('\n') {
                    out.push_str("#raw(\"");
                    out.push_str(&escape_typst_string(code));
                    out.push_str("\")");
                    i += 2 + end_rel;
                    continue;
                }
            }
        }

        // Markdown image ![alt](url) -> escaped [Image: alt] (never fetch remote images)
        if rest.starts_with("![") {
            if let Some((alt, _url, consumed)) = parse_link_at(&rest[1..]) {
                out.push_str("\\[Image: ");
                out.push_str(&escape_typst_content(alt.trim()));
                out.push_str("\\]");
                i += 1 + consumed;
                continue;
            }
        }

        // Markdown link [label](url) -> allowlist http/https/mailto only
        if allow_links && rest.starts_with('[') {
            if let Some((label, url, consumed)) = parse_link_at(rest) {
                let trimmed_url = url.trim();
                if is_safe_url(trimmed_url) {
                    out.push_str("#link(\"");
                    out.push_str(&escape_typst_string(trimmed_url));
                    out.push_str("\")[");
                    out.push_str(&render_inline_typst(label, false));
                    out.push(']');
                } else {
                    out.push_str(&render_inline_typst(label, false));
                }
                i += consumed;
                continue;
            }
        }

        // Strong **text** -> #strong[...]
        if let Some(after_bold) = rest.strip_prefix("**") {
            if let Some(end_rel) = after_bold.find("**") {
                let inner = &after_bold[..end_rel];
                if !inner.is_empty() && !inner.starts_with(' ') && !inner.ends_with(' ') {
                    out.push_str("#strong[");
                    out.push_str(&render_inline_typst(inner, allow_links));
                    out.push(']');
                    i += 4 + end_rel;
                    continue;
                }
            }
        }

        // Emphasis *text* -> #emph[...]
        if let Some(after_star) = rest.strip_prefix('*') {
            if !rest.starts_with("**") {
                if let Some(end_rel) = after_star.find('*') {
                    let inner = &after_star[..end_rel];
                    if !inner.is_empty() && !inner.starts_with(' ') && !inner.ends_with(' ') {
                        out.push_str("#emph[");
                        out.push_str(&render_inline_typst(inner, allow_links));
                        out.push(']');
                        i += 2 + end_rel;
                        continue;
                    }
                }
            }
        }

        // Emphasis _text_ only at word boundaries so snake_case stays literal
        let prev_is_alnum = i > 0
            && input[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric());
        if !prev_is_alnum && bytes.get(i) == Some(&b'_') {
            if let Some(end_rel) = rest[1..].find('_') {
                let inner = &rest[1..1 + end_rel];
                let after_idx = i + 2 + end_rel;
                let next_is_alnum = input[after_idx..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphanumeric());
                if !inner.is_empty()
                    && !next_is_alnum
                    && !inner.starts_with(' ')
                    && !inner.ends_with(' ')
                {
                    out.push_str("#emph[");
                    out.push_str(&render_inline_typst(inner, allow_links));
                    out.push(']');
                    i = after_idx;
                    continue;
                }
            }
        }

        if let Some(ch) = rest.chars().next() {
            push_escaped_typst_char(&mut out, ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

fn parse_heading_line(line: &str) -> Option<(usize, &str)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let after = &trimmed[hashes..];
    if after.starts_with(' ') || after.is_empty() {
        Some((hashes, after.trim()))
    } else {
        None
    }
}

fn is_horizontal_rule(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() < 3 {
        return false;
    }
    let first = compact.chars().next().unwrap_or(' ');
    matches!(first, '-' | '*' | '_') && compact.chars().all(|c| c == first)
}

fn split_table_cells(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let stripped = trimmed
        .strip_prefix('|')
        .unwrap_or(trimmed)
        .strip_suffix('|')
        .unwrap_or(trimmed.strip_prefix('|').unwrap_or(trimmed));
    stripped
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
}

fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('|') && !trimmed.contains('-') {
        return false;
    }
    let cells = split_table_cells(trimmed);
    if cells.is_empty() {
        return false;
    }
    cells.iter().all(|cell| {
        let c = cell.trim();
        let core = c.trim_start_matches(':').trim_end_matches(':');
        core.len() >= 3 && core.chars().all(|ch| ch == '-')
    })
}

fn parse_unordered_list(line: &str) -> Option<(usize, &str)> {
    let leading = line.chars().take_while(|c| *c == ' ').count();
    let rest = &line[leading..];
    for prefix in ["- ", "* ", "+ "] {
        if let Some(body) = rest.strip_prefix(prefix) {
            return Some((leading / 2, body.trim_start()));
        }
    }
    None
}

fn parse_ordered_list(line: &str) -> Option<(usize, &str)> {
    let leading = line.chars().take_while(|c| *c == ' ').count();
    let rest = &line[leading..];
    let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let after = &rest[digits..];
    after
        .strip_prefix(". ")
        .map(|body| (leading / 2, body.trim_start()))
}

fn starts_block_construct(line: &str, next_line: Option<&str>) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("```")
        || trimmed.starts_with("~~~")
        || trimmed.starts_with('>')
        || parse_heading_line(line).is_some()
        || is_horizontal_rule(line)
        || parse_unordered_list(line).is_some()
        || parse_ordered_list(line).is_some()
        || (line.contains('|') && next_line.is_some_and(is_table_separator))
}

pub fn markdown_to_typst_body(md: &str) -> String {
    let normalized = md.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.lines().collect();
    let mut blocks: Vec<String> = Vec::new();
    let mut idx = 0;

    while idx < lines.len() {
        let line = lines[idx];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            idx += 1;
            continue;
        }

        // Fenced code blocks (``` or ~~~)
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let fence_char = if trimmed.starts_with('`') { '`' } else { '~' };
            let lang = sanitize_code_lang(trimmed.trim_start_matches(fence_char));
            idx += 1;
            let mut code_lines = Vec::new();
            while idx < lines.len() {
                let cur_trim = lines[idx].trim();
                let closing_len = cur_trim.chars().take_while(|&c| c == fence_char).count();
                if closing_len >= 3 && cur_trim[closing_len..].trim().is_empty() {
                    idx += 1;
                    break;
                }
                code_lines.push(lines[idx]);
                idx += 1;
            }
            let code_body = code_lines.join("\n");
            let fence_len = (max_consecutive_char(&code_body, '`') + 1).max(3);
            let fence = "`".repeat(fence_len);
            let mut block = String::new();
            block.push_str(&fence);
            if !lang.is_empty() {
                block.push_str(&lang);
            }
            block.push('\n');
            block.push_str(&code_body);
            block.push('\n');
            block.push_str(&fence);
            blocks.push(block);
            continue;
        }

        // Headings
        if let Some((level, text)) = parse_heading_line(line) {
            let eq = "=".repeat(level);
            blocks.push(format!("{eq} {}", render_inline_typst(text, true)));
            idx += 1;
            continue;
        }

        // Horizontal rule
        if is_horizontal_rule(line) {
            blocks.push("#line(length: 100%, stroke: 0.6pt + luma(205))".to_string());
            idx += 1;
            continue;
        }

        // Pipe table (header + separator + data rows)
        if line.contains('|') && lines.get(idx + 1).copied().is_some_and(is_table_separator) {
            let headers = split_table_cells(line);
            let col_count = headers.len().max(1);
            idx += 2;
            let mut rows: Vec<Vec<String>> = Vec::new();
            while idx < lines.len() {
                let row_line = lines[idx].trim();
                if row_line.is_empty() || !row_line.contains('|') {
                    break;
                }
                rows.push(split_table_cells(row_line));
                idx += 1;
            }

            let mut tbl = format!(
                "#table(\n  columns: {col_count},\n  inset: 7pt,\n  stroke: 0.5pt + luma(200),\n  fill: (_, y) => if y == 0 {{ luma(242) }} else {{ none }},\n"
            );
            tbl.push_str("  ");
            for (c_idx, h) in headers.iter().enumerate() {
                if c_idx > 0 {
                    tbl.push_str(", ");
                }
                tbl.push_str("[#strong[");
                tbl.push_str(&render_inline_typst(h, true));
                tbl.push_str("]]");
            }
            tbl.push_str(",\n");

            for row in rows {
                tbl.push_str("  ");
                for c_idx in 0..col_count {
                    if c_idx > 0 {
                        tbl.push_str(", ");
                    }
                    let cell = row.get(c_idx).map(String::as_str).unwrap_or("");
                    tbl.push('[');
                    tbl.push_str(&render_inline_typst(cell, true));
                    tbl.push(']');
                }
                tbl.push_str(",\n");
            }
            tbl.push(')');
            blocks.push(tbl);
            continue;
        }

        // Blockquotes
        if trimmed.starts_with('>') {
            let mut quote_lines = Vec::new();
            while idx < lines.len() {
                let cur_trim = lines[idx].trim();
                if let Some(stripped) = cur_trim.strip_prefix('>') {
                    quote_lines.push(render_inline_typst(stripped.trim_start(), true));
                    idx += 1;
                } else {
                    break;
                }
            }
            blocks.push(format!(
                "#block(inset: (left: 10pt, y: 5pt), stroke: (left: 2pt + luma(165)))[\n  {}\n]",
                quote_lines.join(" \\\n  ")
            ));
            continue;
        }

        // Lists (unordered & ordered)
        if parse_unordered_list(line).is_some() || parse_ordered_list(line).is_some() {
            let mut list_lines = Vec::new();
            while idx < lines.len() {
                let cur = lines[idx];
                if let Some((depth, body)) = parse_unordered_list(cur) {
                    let indent = "  ".repeat(depth.min(4));
                    list_lines.push(format!("{indent}- {}", render_inline_typst(body, true)));
                    idx += 1;
                } else if let Some((depth, body)) = parse_ordered_list(cur) {
                    let indent = "  ".repeat(depth.min(4));
                    list_lines.push(format!("{indent}+ {}", render_inline_typst(body, true)));
                    idx += 1;
                } else {
                    break;
                }
            }
            blocks.push(list_lines.join("\n"));
            continue;
        }

        // Paragraph
        let mut para_lines = Vec::new();
        while idx < lines.len() {
            let cur = lines[idx];
            if cur.trim().is_empty() || starts_block_construct(cur, lines.get(idx + 1).copied()) {
                break;
            }
            para_lines.push(cur.trim());
            idx += 1;
        }
        if !para_lines.is_empty() {
            let joined = para_lines.join(" ");
            blocks.push(render_inline_typst(&joined, true));
        }
    }

    blocks.join("\n\n")
}

fn template_preamble(template: MdPdfTemplate) -> &'static str {
    match template {
        MdPdfTemplate::CleanReport => {
            r##"// DevBox Built-in Template: Clean Report
#set page(
  paper: "a4",
  margin: (x: 2.1cm, y: 2.2cm),
  footer: context [
    #set text(size: 8.5pt, fill: luma(120))
    #h(1fr)
    Page #counter(page).display("1 / 1", both: true)
  ]
)
#set text(font: ("IBM Plex Sans", "Liberation Sans", "Arial"), size: 10.5pt, fill: rgb("#111827"))
#set par(leading: 0.68em, justify: false)
#set heading(numbering: none)
#show heading.where(level: 1): it => block(above: 1.4em, below: 0.7em)[
  #set text(size: 16pt, weight: "bold", fill: rgb("#0f172a"))
  #it
]
#show heading.where(level: 2): it => block(above: 1.2em, below: 0.5em)[
  #set text(size: 12.5pt, weight: "semibold", fill: rgb("#1e293b"))
  #it
]
"##
        }
        MdPdfTemplate::Academic => {
            r##"// DevBox Built-in Template: Academic
#set page(
  paper: "a4",
  margin: (x: 2.5cm, y: 2.5cm),
  numbering: "1",
)
#set text(font: ("Libertinus Serif", "Georgia", "Times New Roman"), size: 11pt, fill: rgb("#111827"))
#set par(leading: 0.75em, justify: true)
#set heading(numbering: "1.1")
#show heading: it => block(above: 1.3em, below: 0.6em)[
  #set text(weight: "bold")
  #it
]
"##
        }
        MdPdfTemplate::MinimalCv => {
            r##"// DevBox Built-in Template: Minimal CV
#set page(
  paper: "a4",
  margin: (x: 1.5cm, y: 1.4cm),
)
#set text(font: ("IBM Plex Sans", "Liberation Sans", "Arial"), size: 9.8pt, fill: rgb("#18181b"))
#set par(leading: 0.58em, justify: false)
#set heading(numbering: none)
#show heading.where(level: 1): it => block(above: 0.9em, below: 0.45em)[
  #set text(size: 14pt, weight: "bold", tracking: 0.02em)
  #it
]
#show heading.where(level: 2): it => block(above: 1.0em, below: 0.35em)[
  #set text(size: 10.5pt, weight: "bold", fill: rgb("#1d4ed8"))
  #upper(it.body)
  #v(-4pt)
  #line(length: 100%, stroke: 0.6pt + rgb("#cbd5e1"))
]
"##
        }
    }
}

pub fn render_typst_document(req: &MdToPdfRequest) -> String {
    let mut out = String::from(template_preamble(req.template));
    let title = sanitize_metadata_text(req.title.as_deref());
    let author = sanitize_metadata_text(req.author.as_deref());

    if title.is_some() || author.is_some() {
        let mut info_parts = Vec::new();
        if let Some(t) = title.as_deref() {
            info_parts.push(format!("title: \"{}\"", escape_typst_string(t)));
        }
        if let Some(a) = author.as_deref() {
            info_parts.push(format!("author: \"{}\"", escape_typst_string(a)));
        }
        out.push_str(&format!("#set document({})\n\n", info_parts.join(", ")));

        match req.template {
            MdPdfTemplate::Academic => {
                out.push_str("#align(center)[\n");
                if let Some(t) = title.as_deref() {
                    out.push_str(&format!(
                        "  #text(size: 18pt, weight: \"bold\")[{}]\n",
                        escape_typst_content(t)
                    ));
                }
                if let Some(a) = author.as_deref() {
                    out.push_str(&format!(
                        "  #v(4pt)\n  #text(size: 11pt, fill: luma(80))[{}]\n",
                        escape_typst_content(a)
                    ));
                }
                out.push_str(
                    "]\n#v(8pt)\n#line(length: 100%, stroke: 0.6pt + luma(190))\n#v(10pt)\n\n",
                );
            }
            MdPdfTemplate::CleanReport | MdPdfTemplate::MinimalCv => {
                out.push_str("#block(below: 12pt)[\n");
                if let Some(t) = title.as_deref() {
                    out.push_str(&format!(
                        "  #text(size: 19pt, weight: \"bold\")[{}]\n",
                        escape_typst_content(t)
                    ));
                }
                if let Some(a) = author.as_deref() {
                    out.push_str(&format!(
                        "  #v(3pt)\n  #text(size: 10pt, fill: luma(100))[Author: {}]\n",
                        escape_typst_content(a)
                    ));
                }
                out.push_str("  #v(6pt)\n  #line(length: 100%, stroke: 0.8pt + luma(200))\n]\n\n");
            }
        }
    }

    let body = markdown_to_typst_body(&req.markdown);
    out.push_str(&body);
    out.push('\n');
    out
}

pub fn build_typst_compile_args(
    root_dir: &Path,
    input_typ: &Path,
    output_pdf: &Path,
) -> Vec<String> {
    vec![
        "compile".to_string(),
        "--root".to_string(),
        root_dir.to_string_lossy().into_owned(),
        input_typ.to_string_lossy().into_owned(),
        output_pdf.to_string_lossy().into_owned(),
    ]
}

pub fn build_pandoc_md_to_pdf_args(
    input_md: &Path,
    output_pdf: &Path,
    title: Option<&str>,
    author: Option<&str>,
    template: MdPdfTemplate,
    use_typst_engine: bool,
) -> Vec<String> {
    let mut args = vec![
        "--from".to_string(),
        "markdown".to_string(),
        "--to".to_string(),
        "pdf".to_string(),
        "--standalone".to_string(),
    ];

    if use_typst_engine {
        args.push("--pdf-engine=typst".to_string());
    }

    let margin = match template {
        MdPdfTemplate::CleanReport => {
            "margin-left=2.1cm,margin-right=2.1cm,margin-top=2.2cm,margin-bottom=2.2cm"
        }
        MdPdfTemplate::Academic => {
            "margin-left=2.5cm,margin-right=2.5cm,margin-top=2.5cm,margin-bottom=2.5cm"
        }
        MdPdfTemplate::MinimalCv => {
            "margin-left=1.5cm,margin-right=1.5cm,margin-top=1.4cm,margin-bottom=1.4cm"
        }
    };
    for pair in margin.split(',') {
        args.push("-V".to_string());
        args.push(pair.to_string());
    }

    if let Some(t) = sanitize_metadata_text(title) {
        args.push("-M".to_string());
        args.push(format!("title={t}"));
    }
    if let Some(a) = sanitize_metadata_text(author) {
        args.push("-M".to_string());
        args.push(format!("author={a}"));
    }

    args.push("-o".to_string());
    args.push(output_pdf.to_string_lossy().into_owned());
    args.push("--".to_string());
    args.push(input_md.to_string_lossy().into_owned());
    args
}

pub async fn run_md_to_pdf_job(
    ctx: JobContext,
    req: MdToPdfRequest,
    typst_available: bool,
) -> Result<Option<JobOutput>, AppError> {
    let engine_label = req.engine.as_str();
    let template_label = req.template.label();
    ctx.report_progress(
        15,
        format!("Preparing {template_label} document ({engine_label})..."),
    )
    .await?;

    let output_pdf = ctx.work_dir.join("output.pdf");
    let (bin, args, input_artifact) = match req.engine {
        MdPdfEngine::Typst => {
            let typ_path = ctx.work_dir.join("input.typ");
            let rendered = render_typst_document(&req);
            tokio::fs::write(&typ_path, rendered.as_bytes()).await?;
            let args = build_typst_compile_args(&ctx.work_dir, &typ_path, &output_pdf);
            ("typst", args, typ_path)
        }
        MdPdfEngine::Pandoc => {
            let md_path = ctx.work_dir.join("input.md");
            tokio::fs::write(&md_path, req.markdown.as_bytes()).await?;
            let args = build_pandoc_md_to_pdf_args(
                &md_path,
                &output_pdf,
                req.title.as_deref(),
                req.author.as_deref(),
                req.template,
                typst_available,
            );
            ("pandoc", args, md_path)
        }
    };

    ctx.report_progress(45, format!("Compiling PDF with {bin}..."))
        .await?;

    let child = Command::new(bin)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| AppError::External(format!("failed to start {bin}: {err}")))?;

    let output = tokio::select! {
        _ = ctx.cancel_token.cancelled() => {
            let _ = tokio::fs::remove_file(&input_artifact).await;
            return Ok(None);
        }
        wait_res = tokio::time::timeout(Duration::from_secs(120), child.wait_with_output()) => {
            match wait_res {
                Ok(Ok(out)) => out,
                Ok(Err(err)) => {
                    let _ = tokio::fs::remove_file(&input_artifact).await;
                    return Err(AppError::External(format!("failed waiting on {bin}: {err}")));
                }
                Err(_) => {
                    let _ = tokio::fs::remove_file(&input_artifact).await;
                    return Err(AppError::External(format!("{bin} compilation timed out after 120s")));
                }
            }
        }
    };

    if ctx.cancel_token.is_cancelled() {
        let _ = tokio::fs::remove_file(&input_artifact).await;
        return Ok(None);
    }

    let _ = tokio::fs::remove_file(&input_artifact).await;

    if !output.status.success() {
        let stderr_snip: String = String::from_utf8_lossy(&output.stderr)
            .lines()
            .take(4)
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(AppError::External(format!(
            "{bin} exited with {}: {}",
            output.status,
            if stderr_snip.is_empty() {
                "no stderr details".to_string()
            } else {
                stderr_snip
            }
        )));
    }

    ctx.report_progress(90, "Verifying compiled PDF output...")
        .await?;

    let meta = tokio::fs::metadata(&output_pdf).await.map_err(|_| {
        AppError::External(format!(
            "{bin} finished without producing expected output PDF"
        ))
    })?;
    if meta.len() == 0 {
        return Err(AppError::External(format!(
            "{bin} produced an empty output PDF"
        )));
    }

    let filename = suggested_pdf_filename(req.title.as_deref(), req.template);
    Ok(Some(JobOutput {
        path: output_pdf,
        filename,
        mime: PDF_MIME.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_rejects_empty_and_oversized_markdown() {
        let empty = MdToPdfRequest {
            markdown: "   \n\t ".to_string(),
            title: None,
            author: None,
            template: MdPdfTemplate::CleanReport,
            engine: MdPdfEngine::Typst,
        };
        assert!(matches!(
            validate_md_to_pdf_request(&empty),
            Err(AppError::Validation(_))
        ));

        let oversized = MdToPdfRequest {
            markdown: "a".repeat(MAX_MARKDOWN_BYTES + 1),
            title: None,
            author: None,
            template: MdPdfTemplate::CleanReport,
            engine: MdPdfEngine::Typst,
        };
        assert!(matches!(
            validate_md_to_pdf_request(&oversized),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn typst_escaping_blocks_code_injection_and_unsafe_links() {
        let malicious = concat!(
            "Try #include \"secret.typ\" and #read(\"/etc/passwd\") with $x^2$ and @ref.\n\n",
            "Click [bad](javascript:alert(1)) or [ok](https://example.com/docs)."
        );
        let rendered = markdown_to_typst_body(malicious);
        assert!(rendered.contains("\\#include"));
        assert!(rendered.contains("\\#read"));
        assert!(rendered.contains("\\$x\\^2\\$") || rendered.contains("\\$"));
        assert!(rendered.contains("\\@ref"));
        assert!(!rendered.contains(" #include"));
        assert!(!rendered.contains(" #read"));
        assert!(!rendered.contains("javascript:"));
        assert!(rendered.contains("#link(\"https://example.com/docs\")[ok]"));
    }

    #[test]
    fn markdown_to_typst_renders_headings_lists_code_quotes_and_tables() {
        let md = "\
# Architecture Review

Overview with **bold**, *italic*, `snake_case_id`, and `inline_code`.

> Important security constraint

- Item one
- Item two

1. First step
2. Second step

| Component | Status |
| --- | --- |
| Typst | Ready |

```rust
fn main() {
    println!(\"hi\");
}
```
";
        let typ = markdown_to_typst_body(md);
        assert!(typ.contains("= Architecture Review"));
        assert!(typ.contains("#strong[bold]"));
        assert!(typ.contains("#emph[italic]"));
        assert!(typ.contains("#raw(\"snake_case_id\")"));
        assert!(typ.contains("#block(inset: (left: 10pt, y: 5pt)"));
        assert!(typ.contains("- Item one"));
        assert!(typ.contains("+ First step"));
        assert!(typ.contains("#table(\n  columns: 2"));
        assert!(typ.contains("[#strong[Component]], [#strong[Status]]"));
        assert!(typ.contains("```rust\nfn main()"));
    }

    #[test]
    fn all_three_templates_render_distinct_preambles_and_metadata() {
        for template in [
            MdPdfTemplate::CleanReport,
            MdPdfTemplate::Academic,
            MdPdfTemplate::MinimalCv,
        ] {
            let req = MdToPdfRequest {
                markdown: "# Hello\n\nBody text.".to_string(),
                title: Some("Quarterly Report\n2026".to_string()),
                author: Some("DevBox\tUser".to_string()),
                template,
                engine: MdPdfEngine::Typst,
            };
            let doc = render_typst_document(&req);
            assert!(doc.contains(
                "#set document(title: \"Quarterly Report 2026\", author: \"DevBox User\")"
            ));
            assert!(doc.contains(&format!("Template: {}", template.label())));
            assert!(doc.contains("= Hello"));
        }
    }

    #[test]
    fn typst_and_pandoc_arg_builders_use_safe_separate_args() {
        let root = Path::new("work_root");
        let typ = Path::new("work_root/input.typ");
        let pdf = Path::new("work_root/output.pdf");
        let typ_args = build_typst_compile_args(root, typ, pdf);
        assert_eq!(typ_args[0], "compile");
        assert_eq!(typ_args[1], "--root");
        assert_eq!(typ_args[2], "work_root");

        let md = Path::new("work_root/input.md");
        let pandoc_args = build_pandoc_md_to_pdf_args(
            md,
            pdf,
            Some("My Title\nNext"),
            Some("Alice"),
            MdPdfTemplate::Academic,
            true,
        );
        assert!(pandoc_args.contains(&"--pdf-engine=typst".to_string()));
        assert!(pandoc_args.contains(&"title=My Title Next".to_string()));
        assert!(pandoc_args.contains(&"author=Alice".to_string()));
        assert!(pandoc_args.contains(&"--".to_string()));
    }
}
