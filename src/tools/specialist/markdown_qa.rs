use serde::{Deserialize, Serialize};

use crate::ai::{AiMessage, AiProvider, AiRequest, AiRole};
use crate::error::AppError;

pub const MAX_QA_MARKDOWN_BYTES: usize = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkdownQaMode {
    #[default]
    Summarize,
    Qa,
    ExtractActions,
}

#[derive(Debug, Deserialize)]
pub struct MarkdownQaRequest {
    pub markdown: String,
    #[serde(default)]
    pub mode: MarkdownQaMode,
    #[serde(default)]
    pub question: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkdownDocStats {
    pub heading_count: usize,
    pub word_count: usize,
    pub char_count: usize,
    pub code_block_count: usize,
    pub outline: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkdownQaResponse {
    pub mode: MarkdownQaMode,
    pub stats: MarkdownDocStats,
    pub answer: String,
    pub provider: String,
    pub model: String,
    pub latency_ms: u64,
}

pub fn analyze_markdown_stats(md: &str) -> MarkdownDocStats {
    let mut heading_count = 0usize;
    let mut code_block_count = 0usize;
    let mut in_code = false;
    let mut outline = Vec::new();

    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            if !in_code {
                code_block_count += 1;
            }
            in_code = !in_code;
            continue;
        }
        if !in_code && trimmed.starts_with('#') {
            let hashes = trimmed.chars().take_while(|&c| c == '#').count();
            if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
                heading_count += 1;
                if outline.len() < 30 {
                    outline.push(trimmed.to_string());
                }
            }
        }
    }

    MarkdownDocStats {
        heading_count,
        word_count: md.split_whitespace().count(),
        char_count: md.chars().count(),
        code_block_count,
        outline,
    }
}

pub fn validate_markdown_qa_request(req: &MarkdownQaRequest) -> Result<(), AppError> {
    if req.markdown.trim().is_empty() {
        return Err(AppError::Validation(
            "Markdown content cannot be empty.".to_string(),
        ));
    }
    if req.markdown.len() > MAX_QA_MARKDOWN_BYTES {
        return Err(AppError::Validation(format!(
            "Markdown exceeds {} KiB limit.",
            MAX_QA_MARKDOWN_BYTES / 1024
        )));
    }
    if req.mode == MarkdownQaMode::Qa
        && req
            .question
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        return Err(AppError::Validation(
            "Enter a question when using Q&A mode.".to_string(),
        ));
    }
    Ok(())
}

pub async fn run_markdown_qa(
    http: &reqwest::Client,
    provider: &AiProvider,
    req: &MarkdownQaRequest,
) -> Result<MarkdownQaResponse, AppError> {
    validate_markdown_qa_request(req)?;
    let stats = analyze_markdown_stats(&req.markdown);

    let system_prompt = "You analyze local Markdown notes accurately and concisely. Rely strictly on the provided Markdown context; if an answer is missing from the notes, state that clearly without guessing.";

    let user_prompt = match req.mode {
        MarkdownQaMode::Summarize => format!(
            "Summarize the following Markdown document into key takeaways (bullet points + 1 short summary paragraph):\n\n{}",
            req.markdown
        ),
        MarkdownQaMode::ExtractActions => format!(
            "Extract concrete action items, TODOs, decisions, and open questions from this Markdown document as a clean checklist:\n\n{}",
            req.markdown
        ),
        MarkdownQaMode::Qa => format!(
            "Answer the question strictly using the Markdown document below.\nQuestion: {}\n\nMarkdown:\n{}",
            req.question.as_deref().unwrap_or("").trim(),
            req.markdown
        ),
    };

    let ai_resp = provider
        .complete(
            http,
            &AiRequest {
                messages: vec![
                    AiMessage {
                        role: AiRole::System,
                        content: system_prompt.to_string(),
                    },
                    AiMessage {
                        role: AiRole::User,
                        content: user_prompt,
                    },
                ],
                max_tokens: Some(1200),
                temperature: Some(0.2),
            },
        )
        .await?;

    Ok(MarkdownQaResponse {
        mode: req.mode,
        stats,
        answer: ai_resp.content,
        provider: ai_resp.provider,
        model: ai_resp.model,
        latency_ms: ai_resp.latency_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyze_markdown_stats_counts_headings_and_code_blocks() {
        let md = "# Title\n\nIntro words.\n\n## Section\n\n```rust\n// # not a heading\nfn a() {}\n```\n";
        let stats = analyze_markdown_stats(md);
        assert_eq!(stats.heading_count, 2);
        assert_eq!(stats.code_block_count, 1);
        assert_eq!(stats.outline, vec!["# Title", "## Section"]);
    }
}
