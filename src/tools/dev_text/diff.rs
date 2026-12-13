use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};

use crate::error::AppError;

const MAX_DIFF_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiffMode {
    Lines,
    Words,
}

#[derive(Debug, Deserialize)]
pub struct DiffRequest {
    pub left: String,
    pub right: String,
    pub mode: Option<DiffMode>,
    pub ignore_whitespace: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct DiffChunk {
    pub tag: &'static str,
    pub old_index: Option<usize>,
    pub new_index: Option<usize>,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct DiffResponse {
    pub added: usize,
    pub removed: usize,
    pub unchanged: usize,
    pub chunks: Vec<DiffChunk>,
}

pub fn compute_diff(req: &DiffRequest) -> Result<DiffResponse, AppError> {
    if req.left.len() > MAX_DIFF_BYTES || req.right.len() > MAX_DIFF_BYTES {
        return Err(AppError::Validation(
            "Each diff input cannot exceed 256 KiB.".to_string(),
        ));
    }

    let mode = req.mode.unwrap_or(DiffMode::Lines);
    let ignore_ws = req.ignore_whitespace.unwrap_or(false);

    let (left_norm, right_norm) = if ignore_ws && mode == DiffMode::Lines {
        (normalize_lines(&req.left), normalize_lines(&req.right))
    } else {
        (req.left.clone(), req.right.clone())
    };

    let diff = match mode {
        DiffMode::Lines => TextDiff::from_lines(&left_norm, &right_norm),
        DiffMode::Words => TextDiff::from_words(&left_norm, &right_norm),
    };

    let mut added = 0_usize;
    let mut removed = 0_usize;
    let mut unchanged = 0_usize;
    let mut chunks = Vec::new();

    for change in diff.iter_all_changes() {
        let tag = match change.tag() {
            ChangeTag::Equal => {
                unchanged += 1;
                "equal"
            }
            ChangeTag::Delete => {
                removed += 1;
                "delete"
            }
            ChangeTag::Insert => {
                added += 1;
                "insert"
            }
        };

        let value = match mode {
            DiffMode::Lines => change.value().trim_end_matches(['\r', '\n']).to_string(),
            DiffMode::Words => change.value().to_string(),
        };

        chunks.push(DiffChunk {
            tag,
            old_index: change.old_index().map(|i| i + 1),
            new_index: change.new_index().map(|i| i + 1),
            value,
        });
    }

    Ok(DiffResponse {
        added,
        removed,
        unchanged,
        chunks,
    })
}

fn normalize_lines(input: &str) -> String {
    let mut lines: Vec<&str> = input.lines().map(str::trim).collect();
    if input.ends_with('\n') {
        lines.push("");
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_line_diff_counts_and_chunks() {
        let res = compute_diff(&DiffRequest {
            left: "PORT=3000\nDB=sqlite\n".to_string(),
            right: "PORT=3000\nDB=postgres\nCACHE=redis\n".to_string(),
            mode: Some(DiffMode::Lines),
            ignore_whitespace: Some(false),
        })
        .expect("compute diff");

        assert_eq!(res.unchanged, 1);
        assert_eq!(res.removed, 1);
        assert_eq!(res.added, 2);
        assert!(res
            .chunks
            .iter()
            .any(|c| c.tag == "insert" && c.value == "CACHE=redis"));
    }
}
