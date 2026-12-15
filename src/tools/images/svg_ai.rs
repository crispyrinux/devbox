use serde::{Deserialize, Serialize};

use crate::ai::{AiMessage, AiProvider, AiRequest, AiRole};
use crate::error::AppError;

pub const MAX_SVG_AI_INPUT_BYTES: usize = 128 * 1024;
pub const MAX_CUSTOM_INSTRUCTION_CHARS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SvgRefineMode {
    #[default]
    Cleanup,
    ReactTsx,
    Custom,
}

#[derive(Debug, Deserialize)]
pub struct RefineSvgRequest {
    pub svg: String,
    #[serde(default)]
    pub mode: SvgRefineMode,
    #[serde(default)]
    pub instruction: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RefineSvgResponse {
    pub mode: SvgRefineMode,
    pub output: String,
    pub output_bytes: usize,
    pub provider: String,
    pub model: String,
    pub latency_ms: u64,
}

pub fn validate_refine_svg_request(req: &RefineSvgRequest) -> Result<(), AppError> {
    let trimmed = req.svg.trim();
    if trimmed.is_empty() || !trimmed.contains("<svg") {
        return Err(AppError::Validation(
            "Provide valid SVG markup starting with <svg>.".to_string(),
        ));
    }
    if req.svg.len() > MAX_SVG_AI_INPUT_BYTES {
        return Err(AppError::Validation(format!(
            "SVG exceeds {} KiB limit for AI refinement. Reduce color precision or increase filter_speckle before sending to AI.",
            MAX_SVG_AI_INPUT_BYTES / 1024
        )));
    }
    if req.mode == SvgRefineMode::Custom {
        let instr = req.instruction.as_deref().map(str::trim).unwrap_or("");
        if instr.is_empty() {
            return Err(AppError::Validation(
                "Enter an editing instruction for Custom AI SVG refinement.".to_string(),
            ));
        }
        if instr.chars().count() > MAX_CUSTOM_INSTRUCTION_CHARS {
            return Err(AppError::Validation(format!(
                "Instruction must be <= {MAX_CUSTOM_INSTRUCTION_CHARS} characters."
            )));
        }
    }
    Ok(())
}

pub fn strip_code_fences(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = rest.split_once('\n').map(|(_, body)| body).unwrap_or(rest);
        let stripped = after_lang
            .trim_end()
            .strip_suffix("```")
            .unwrap_or(after_lang);
        return stripped.trim().to_string();
    }
    trimmed.to_string()
}

pub async fn run_svg_ai_refine(
    http: &reqwest::Client,
    provider: &AiProvider,
    req: &RefineSvgRequest,
) -> Result<RefineSvgResponse, AppError> {
    validate_refine_svg_request(req)?;

    let (system_prompt, user_prompt) = match req.mode {
        SvgRefineMode::Cleanup => (
            "You are an SVG optimization engineer. Clean and simplify the provided SVG markup: merge near-identical palette colors, ensure clean viewBox, remove redundant attributes or tiny noise paths without losing visual fidelity, and never add <script> or event handlers. Return ONLY valid raw <svg>...</svg> markup with no markdown fences or explanation."
                .to_string(),
            format!("Optimize and clean this SVG:\n\n{}", req.svg.trim()),
        ),
        SvgRefineMode::ReactTsx => (
            "You are a senior React + TypeScript developer. Convert the provided SVG into a clean, accessible, typed React TSX component accepting SVGProps<SVGSVGElement>. Use camelCase JSX attributes (strokeWidth, fillRule, viewBox, etc.) and never include <script> tags. Return ONLY the TSX component code with no markdown fences."
                .to_string(),
            format!("Convert this SVG into a React TSX component:\n\n{}", req.svg.trim()),
        ),
        SvgRefineMode::Custom => {
            let instr = req.instruction.as_deref().unwrap_or("").trim();
            (
                "You are a precision SVG code editor. Apply the user's requested edit cleanly to the provided SVG markup without introducing <script> tags or unsafe attributes. Return ONLY the updated raw <svg>...</svg> markup with no markdown fences or explanation."
                    .to_string(),
                format!(
                    "Instruction:\n{instr}\n\nSource SVG:\n{}",
                    req.svg.trim()
                ),
            )
        }
    };

    let ai_req = AiRequest {
        messages: vec![
            AiMessage {
                role: AiRole::System,
                content: system_prompt,
            },
            AiMessage {
                role: AiRole::User,
                content: user_prompt,
            },
        ],
        max_tokens: Some(4096),
        temperature: Some(0.1),
    };

    let ai_resp = provider.complete(http, &ai_req).await?;
    let output = strip_code_fences(&ai_resp.content);

    Ok(RefineSvgResponse {
        mode: req.mode,
        output_bytes: output.len(),
        output,
        provider: ai_resp.provider,
        model: ai_resp.model,
        latency_ms: ai_resp.latency_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_svg_ai_requests_and_strips_code_fences() {
        assert!(validate_refine_svg_request(&RefineSvgRequest {
            svg: "not svg".to_string(),
            mode: SvgRefineMode::Cleanup,
            instruction: None,
        })
        .is_err());

        assert!(validate_refine_svg_request(&RefineSvgRequest {
            svg: "<svg></svg>".to_string(),
            mode: SvgRefineMode::Custom,
            instruction: Some("   ".to_string()),
        })
        .is_err());

        assert!(validate_refine_svg_request(&RefineSvgRequest {
            svg: "<svg viewBox=\"0 0 10 10\"></svg>".to_string(),
            mode: SvgRefineMode::Cleanup,
            instruction: None,
        })
        .is_ok());

        let cleaned = strip_code_fences("```svg\n<svg></svg>\n```");
        assert_eq!(cleaned, "<svg></svg>");
    }
}
