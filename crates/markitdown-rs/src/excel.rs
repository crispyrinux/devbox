use std::io::Cursor;

use calamine::{open_workbook_auto_from_rs, Reader};

use crate::error::MarkitdownError;

pub fn excel_to_markdown(
    bytes: &[u8],
    max_rows_per_sheet: usize,
) -> Result<(String, Vec<String>), MarkitdownError> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes))
        .map_err(|err| MarkitdownError::ParseFailed(format!("Excel open error: {err}")))?;

    let sheet_names = workbook.sheet_names();
    if sheet_names.is_empty() {
        return Ok((
            String::new(),
            vec!["Workbook contains no sheets.".to_string()],
        ));
    }

    let mut sections = Vec::with_capacity(sheet_names.len());
    let mut warnings = Vec::new();

    for sheet_name in sheet_names {
        let Ok(range) = workbook.worksheet_range(&sheet_name) else {
            warnings.push(format!("Skipped unreadable sheet '{sheet_name}'."));
            continue;
        };

        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut truncated = false;

        for (idx, row) in range.rows().enumerate() {
            if idx >= max_rows_per_sheet {
                truncated = true;
                break;
            }
            let cells: Vec<String> = row
                .iter()
                .map(|cell| escape_md_cell(&cell.to_string()))
                .collect();
            if cells.iter().all(|c| c.is_empty()) {
                continue;
            }
            rows.push(cells);
        }

        if truncated {
            warnings.push(format!(
                "Sheet '{sheet_name}' was truncated at {max_rows_per_sheet} rows."
            ));
        }

        let mut sec = format!("## {sheet_name}\n\n");
        if rows.is_empty() {
            sec.push_str("_Empty sheet_");
        } else {
            sec.push_str(&render_markdown_table(&rows));
        }
        sections.push(sec);
    }

    Ok((sections.join("\n\n"), warnings))
}

pub fn csv_to_markdown(bytes: &[u8], max_rows: usize) -> (String, Vec<String>) {
    let text = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut warnings = Vec::new();

    for (idx, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if idx >= max_rows {
            warnings.push(format!("CSV input was truncated at {max_rows} rows."));
            break;
        }
        rows.push(
            parse_csv_line(line)
                .into_iter()
                .map(|c| escape_md_cell(&c))
                .collect(),
        );
    }

    if rows.is_empty() {
        (String::new(), warnings)
    } else {
        (render_markdown_table(&rows), warnings)
    }
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            }
            '"' if cur.trim().is_empty() => {
                cur.clear();
                in_quotes = true;
            }
            ',' if !in_quotes => {
                cells.push(cur.trim().to_string());
                cur.clear();
            }
            other => cur.push(other),
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

pub(crate) fn escape_md_cell(raw: &str) -> String {
    raw.replace('\r', "")
        .replace('\n', " ")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

pub(crate) fn render_markdown_table(rows: &[Vec<String>]) -> String {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 {
        return String::new();
    }

    let mut out = String::new();
    let header = &rows[0];
    out.push('|');
    for c in 0..cols {
        out.push(' ');
        out.push_str(header.get(c).map(String::as_str).unwrap_or(""));
        out.push_str(" |");
    }
    out.push('\n');

    out.push('|');
    for _ in 0..cols {
        out.push_str(" --- |");
    }

    for row in rows.iter().skip(1) {
        out.push('\n');
        out.push('|');
        for c in 0..cols {
            out.push(' ');
            out.push_str(row.get(c).map(String::as_str).unwrap_or(""));
            out.push_str(" |");
        }
    }

    out
}
