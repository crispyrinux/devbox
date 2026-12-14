use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;
use zip::ZipArchive;

use crate::error::MarkitdownError;
use crate::excel::{escape_md_cell, render_markdown_table};
use crate::html::normalize_blank_lines;

pub fn docx_to_markdown(bytes: &[u8]) -> Result<String, MarkitdownError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|err| MarkitdownError::InvalidArchive(format!("invalid DOCX ZIP: {err}")))?;

    let mut xml = String::new();
    {
        let mut doc_entry = archive.by_name("word/document.xml").map_err(|_| {
            MarkitdownError::InvalidArchive("DOCX archive is missing word/document.xml".to_string())
        })?;
        doc_entry
            .read_to_string(&mut xml)
            .map_err(|err| MarkitdownError::ParseFailed(format!("failed reading XML: {err}")))?;
    }

    parse_word_document_xml(&xml)
}

fn heading_level_from_style(style: &str) -> Option<usize> {
    let lower = style.trim().to_ascii_lowercase();
    if lower == "title" {
        return Some(1);
    }
    if lower == "subtitle" {
        return Some(2);
    }
    let digits = lower
        .strip_prefix("heading")
        .or_else(|| lower.strip_prefix("heading "))
        .map(str::trim)?;
    let lvl = digits.parse::<usize>().ok()?;
    if (1..=6).contains(&lvl) {
        Some(lvl)
    } else {
        None
    }
}

fn format_run_text(text: &str, bold: bool, italic: bool) -> String {
    if text.is_empty() {
        return String::new();
    }
    let trimmed = text.trim();
    if trimmed.is_empty() || (!bold && !italic) {
        return text.to_string();
    }

    let leading_ws: String = text.chars().take_while(|c| c.is_whitespace()).collect();
    let trailing_ws: String = text
        .chars()
        .rev()
        .take_while(|c| c.is_whitespace())
        .collect::<String>()
        .chars()
        .rev()
        .collect();

    let wrapped = match (bold, italic) {
        (true, true) => format!("***{trimmed}***"),
        (true, false) => format!("**{trimmed}**"),
        (false, true) => format!("*{trimmed}*"),
        (false, false) => trimmed.to_string(),
    };
    format!("{leading_ws}{wrapped}{trailing_ws}")
}

fn parse_word_document_xml(xml: &str) -> Result<String, MarkitdownError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let decoder = reader.decoder();

    let mut blocks: Vec<String> = Vec::new();

    // Paragraph state
    let mut in_paragraph = false;
    let mut heading_level: Option<usize> = None;
    let mut is_list_item = false;
    let mut para_buf = String::new();

    // Run state
    let mut in_run = false;
    let mut in_run_props = false;
    let mut run_bold = false;
    let mut run_italic = false;
    let mut run_text = String::new();
    let mut in_text_node = false;

    // Table state
    let mut table_depth: usize = 0;
    let mut current_table: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_cell_parts: Vec<String> = Vec::new();
    let mut in_cell = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let name = e.local_name();
                match name.as_ref() {
                    b"tbl" => {
                        table_depth += 1;
                        if table_depth == 1 {
                            current_table.clear();
                        }
                    }
                    b"tr" if table_depth == 1 => {
                        current_row.clear();
                    }
                    b"tc" if table_depth == 1 => {
                        in_cell = true;
                        current_cell_parts.clear();
                    }
                    b"p" => {
                        in_paragraph = true;
                        heading_level = None;
                        is_list_item = false;
                        para_buf.clear();
                    }
                    b"numPr" if in_paragraph => {
                        is_list_item = true;
                    }
                    b"pStyle" if in_paragraph => {
                        for attr in e.attributes().flatten() {
                            if attr.key.local_name().as_ref() == b"val" {
                                if let Ok(val) = attr.decode_and_unescape_value(decoder) {
                                    heading_level = heading_level_from_style(&val);
                                }
                            }
                        }
                    }
                    b"r" if in_paragraph => {
                        in_run = true;
                        run_bold = false;
                        run_italic = false;
                        run_text.clear();
                    }
                    b"rPr" if in_run => {
                        in_run_props = true;
                    }
                    b"b" if in_run_props => {
                        run_bold = !is_xml_val_false(e, decoder);
                    }
                    b"i" if in_run_props => {
                        run_italic = !is_xml_val_false(e, decoder);
                    }
                    b"t" if in_run => {
                        in_text_node = true;
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                let name = e.local_name();
                match name.as_ref() {
                    b"pStyle" if in_paragraph => {
                        for attr in e.attributes().flatten() {
                            if attr.key.local_name().as_ref() == b"val" {
                                if let Ok(val) = attr.decode_and_unescape_value(decoder) {
                                    heading_level = heading_level_from_style(&val);
                                }
                            }
                        }
                    }
                    b"numPr" if in_paragraph => {
                        is_list_item = true;
                    }
                    b"b" if in_run_props => {
                        run_bold = !is_xml_val_false(e, decoder);
                    }
                    b"i" if in_run_props => {
                        run_italic = !is_xml_val_false(e, decoder);
                    }
                    b"br" if in_run => {
                        run_text.push('\n');
                    }
                    b"tab" if in_run => {
                        run_text.push('\t');
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref t)) => {
                if in_text_node {
                    if let Ok(decoded) = t.unescape() {
                        run_text.push_str(&decoded);
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let name = e.local_name();
                match name.as_ref() {
                    b"t" => {
                        in_text_node = false;
                    }
                    b"rPr" => {
                        in_run_props = false;
                    }
                    b"r" if in_run => {
                        para_buf.push_str(&format_run_text(&run_text, run_bold, run_italic));
                        in_run = false;
                        run_text.clear();
                    }
                    b"p" if in_paragraph => {
                        let text = para_buf.trim();
                        if !text.is_empty() {
                            if in_cell {
                                current_cell_parts.push(text.to_string());
                            } else if let Some(lvl) = heading_level {
                                blocks.push(format!("{} {text}", "#".repeat(lvl)));
                            } else if is_list_item {
                                blocks.push(format!("- {text}"));
                            } else {
                                blocks.push(text.to_string());
                            }
                        }
                        in_paragraph = false;
                        para_buf.clear();
                    }
                    b"tc" if table_depth == 1 => {
                        let cell_text = escape_md_cell(&current_cell_parts.join(" "));
                        current_row.push(cell_text);
                        current_cell_parts.clear();
                        in_cell = false;
                    }
                    b"tr" if table_depth == 1 => {
                        if !current_row.is_empty() {
                            current_table.push(std::mem::take(&mut current_row));
                        }
                    }
                    b"tbl" => {
                        if table_depth == 1 && !current_table.is_empty() {
                            blocks.push(render_markdown_table(&current_table));
                            current_table.clear();
                        }
                        table_depth = table_depth.saturating_sub(1);
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(MarkitdownError::ParseFailed(format!(
                    "DOCX XML parse error: {err}"
                )));
            }
            _ => {}
        }
    }

    Ok(normalize_blank_lines(&blocks.join("\n\n")))
}

fn is_xml_val_false(e: &quick_xml::events::BytesStart<'_>, decoder: quick_xml::Decoder) -> bool {
    for attr in e.attributes().flatten() {
        if attr.key.local_name().as_ref() == b"val" {
            if let Ok(val) = attr.decode_and_unescape_value(decoder) {
                let lower = val.trim().to_ascii_lowercase();
                if lower == "0" || lower == "false" || lower == "none" {
                    return true;
                }
            }
        }
    }
    false
}
