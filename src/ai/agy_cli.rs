use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::process::Command;

use crate::error::AppError;

use super::{AiMessage, AiRequest, AiResponse, AiRole};

#[derive(Debug, Clone)]
pub struct AgyCliConfig {
    pub binary: String,
    pub model: Option<String>,
    pub timeout_secs: u64,
}

pub async fn is_agy_available(binary: &str) -> bool {
    let fut = Command::new(binary)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    matches!(
        tokio::time::timeout(Duration::from_secs(3), fut).await,
        Ok(Ok(status)) if status.success()
    )
}

pub fn format_prompt_from_messages(messages: &[AiMessage]) -> Result<String, AppError> {
    let mut parts = Vec::new();
    for msg in messages {
        let trimmed = msg.content.trim();
        if trimmed.is_empty() {
            continue;
        }
        match msg.role {
            AiRole::System => parts.push(format!("[System]\n{trimmed}")),
            AiRole::User => parts.push(trimmed.to_string()),
            AiRole::Assistant => parts.push(format!("[Assistant]\n{trimmed}")),
        }
    }

    if parts.is_empty() {
        return Err(AppError::Validation(
            "AI prompt cannot be empty".to_string(),
        ));
    }

    Ok(parts.join("\n\n"))
}

pub async fn run_headless_prompt(
    cfg: &AgyCliConfig,
    req: &AiRequest,
) -> Result<AiResponse, AppError> {
    let prompt = format_prompt_from_messages(&req.messages)?;
    let timeout_secs = cfg.timeout_secs.clamp(5, 180);

    let mut cmd = Command::new(&cfg.binary);
    cmd.arg("--print")
        .arg("--output-format")
        .arg("text")
        .arg("--disable-slash-commands")
        .arg("--print-timeout")
        .arg(format!("{timeout_secs}s"));

    if let Some(model) = cfg
        .model
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        cmd.arg("--model").arg(model);
    }

    cmd.arg("--")
        .arg(prompt)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let started = Instant::now();
    let child_future = cmd.output();
    let output = tokio::time::timeout(Duration::from_secs(timeout_secs + 5), child_future)
        .await
        .map_err(|_| {
            AppError::External(format!("Antigravity CLI timed out after {timeout_secs}s"))
        })?
        .map_err(|err| AppError::External(format!("failed to launch '{}': {err}", cfg.binary)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim().chars().take(240).collect::<String>()
        } else if !stdout.trim().is_empty() {
            stdout.trim().chars().take(240).collect::<String>()
        } else {
            format!("exit status {}", output.status)
        };
        return Err(AppError::External(format!(
            "Antigravity CLI failed: {detail}"
        )));
    }

    let content = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if content.is_empty() {
        return Err(AppError::External(
            "Antigravity CLI returned an empty response".to_string(),
        ));
    }

    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(AiResponse {
        provider: "agy_cli".to_string(),
        model: cfg
            .model
            .clone()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| "agy-default".to_string()),
        content,
        latency_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn agy_cli_builds_safe_args_and_handles_missing_binary() {
        let prompt = format_prompt_from_messages(&[
            AiMessage {
                role: AiRole::System,
                content: "Be brief.".to_string(),
            },
            AiMessage {
                role: AiRole::User,
                content: "Reply OK.".to_string(),
            },
        ])
        .expect("format prompt");
        assert!(prompt.contains("[System]"));
        assert!(prompt.contains("Reply OK."));

        let cfg = AgyCliConfig {
            binary: "definitely-missing-agy-binary-xyz".to_string(),
            model: Some("gemini-2.5-flash".to_string()),
            timeout_secs: 10,
        };
        let req = AiRequest {
            messages: vec![AiMessage {
                role: AiRole::User,
                content: "Reply OK.".to_string(),
            }],
            max_tokens: None,
            temperature: None,
        };

        let err = run_headless_prompt(&cfg, &req).await;
        assert!(matches!(err, Err(AppError::External(_))));
    }
}
