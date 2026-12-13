use fancy_regex::RegexBuilder;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

const MAX_PATTERN_BYTES: usize = 1024;
const MAX_TEXT_BYTES: usize = 100 * 1024;
const MAX_MATCHES: usize = 500;
const REGEX_BACKTRACK_LIMIT: usize = 200_000;

#[derive(Debug, Deserialize)]
pub struct RegexTestRequest {
    pub pattern: String,
    pub text: String,
    pub case_insensitive: Option<bool>,
    pub multiline: Option<bool>,
    pub dot_matches_new_line: Option<bool>,
    pub replace_with: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RegexMatchItem {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub groups: Vec<Option<String>>,
}

#[derive(Debug, Serialize)]
pub struct RegexTestResponse {
    pub match_count: usize,
    pub truncated: bool,
    pub matches: Vec<RegexMatchItem>,
    pub replaced: Option<String>,
}

pub fn test_regex(req: &RegexTestRequest) -> Result<RegexTestResponse, AppError> {
    if req.pattern.is_empty() {
        return Err(AppError::Validation(
            "Regex pattern cannot be empty.".to_string(),
        ));
    }
    if req.pattern.len() > MAX_PATTERN_BYTES {
        return Err(AppError::Validation(
            "Regex pattern cannot exceed 1024 bytes.".to_string(),
        ));
    }
    if req.text.len() > MAX_TEXT_BYTES {
        return Err(AppError::Validation(
            "Test text exceeds the 100 KiB limit.".to_string(),
        ));
    }

    let mut flags = String::new();
    if req.case_insensitive.unwrap_or(false) {
        flags.push('i');
    }
    if req.multiline.unwrap_or(false) {
        flags.push('m');
    }
    if req.dot_matches_new_line.unwrap_or(false) {
        flags.push('s');
    }

    let full_pattern = if flags.is_empty() {
        req.pattern.clone()
    } else {
        format!("(?{flags}){}", req.pattern)
    };

    let regex = RegexBuilder::new(&full_pattern)
        .backtrack_limit(REGEX_BACKTRACK_LIMIT)
        .build()
        .map_err(|err| AppError::Validation(format!("Invalid regex pattern: {err}")))?;

    let mut matches = Vec::new();
    let mut truncated = false;

    for cap_result in regex.captures_iter(&req.text) {
        let captures = cap_result
            .map_err(|err| AppError::Validation(format!("Regex execution error: {err}")))?;

        if matches.len() >= MAX_MATCHES {
            truncated = true;
            break;
        }

        if let Some(full) = captures.get(0) {
            let mut groups = Vec::with_capacity(captures.len().saturating_sub(1));
            for idx in 1..captures.len() {
                groups.push(captures.get(idx).map(|m| m.as_str().to_string()));
            }
            matches.push(RegexMatchItem {
                start: full.start(),
                end: full.end(),
                text: full.as_str().to_string(),
                groups,
            });
        }
    }

    let replaced = req
        .replace_with
        .as_deref()
        .map(|replacement| regex.replace_all(&req.text, replacement).into_owned());

    Ok(RegexTestResponse {
        match_count: matches.len(),
        truncated,
        matches,
        replaced,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_indonesian_phone_numbers_and_captures_prefix() {
        let res = test_regex(&RegexTestRequest {
            pattern: r"^(\+62|0)8\d{8,11}$".to_string(),
            text: "+6281234567890\n085612345678\ninvalid".to_string(),
            case_insensitive: None,
            multiline: Some(true),
            dot_matches_new_line: None,
            replace_with: None,
        })
        .expect("regex test");

        assert_eq!(res.match_count, 2);
        assert_eq!(res.matches[0].groups, vec![Some("+62".to_string())]);
        assert_eq!(res.matches[1].groups, vec![Some("0".to_string())]);
    }

    #[test]
    fn supports_lookahead_and_replacement() {
        let res = test_regex(&RegexTestRequest {
            pattern: r"\w+(?==)".to_string(),
            text: "PORT=3000 HOST=127.0.0.1".to_string(),
            case_insensitive: None,
            multiline: None,
            dot_matches_new_line: None,
            replace_with: Some("KEY".to_string()),
        })
        .expect("lookahead");

        assert_eq!(res.match_count, 2);
        assert_eq!(res.replaced.as_deref(), Some("KEY=3000 KEY=127.0.0.1"));
    }
}
