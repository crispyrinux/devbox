use serde::{Deserialize, Serialize};
use sqlformat::{FormatOptions, Indent, QueryParams};

use crate::error::AppError;

const MAX_SQL_BYTES: usize = 512 * 1024;

#[derive(Debug, Deserialize)]
pub struct SqlFormatRequest {
    pub sql: String,
    pub indent: Option<u8>,
    pub uppercase: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct SqlFormatResponse {
    pub formatted: String,
    pub line_count: usize,
}

pub fn format_sql(req: &SqlFormatRequest) -> Result<SqlFormatResponse, AppError> {
    let trimmed = req.sql.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "SQL query cannot be empty.".to_string(),
        ));
    }
    if req.sql.len() > MAX_SQL_BYTES {
        return Err(AppError::Validation(
            "SQL input exceeds the 512 KiB limit.".to_string(),
        ));
    }

    let indent_spaces = req.indent.unwrap_or(2);
    if indent_spaces != 2 && indent_spaces != 4 {
        return Err(AppError::Validation(
            "Indent must be 2 or 4 spaces.".to_string(),
        ));
    }

    let options = FormatOptions {
        indent: Indent::Spaces(indent_spaces),
        uppercase: Some(req.uppercase.unwrap_or(true)),
        lines_between_queries: 2,
        ..Default::default()
    };

    let formatted = sqlformat::format(trimmed, &QueryParams::None, &options);
    let line_count = formatted.lines().count();

    Ok(SqlFormatResponse {
        formatted,
        line_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_single_line_sql_into_indented_lines() {
        let res = format_sql(&SqlFormatRequest {
            sql: "select u.id, u.email from users u inner join roles r on r.id = u.role_id where u.active = true order by u.created_at desc".to_string(),
            indent: Some(2),
            uppercase: Some(true),
        })
        .expect("format sql");

        assert!(res.formatted.contains("SELECT"));
        assert!(res.formatted.contains("FROM"));
        assert!(res.line_count > 1);
    }
}
