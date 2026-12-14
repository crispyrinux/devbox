use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, BufReader};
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

pub fn build_agy_print_args(cfg: &AgyCliConfig, prompt: &str) -> Vec<String> {
    let timeout_secs = cfg.timeout_secs.clamp(5, 180);
    let mut args = vec![
        "--output-format".to_string(),
        "text".to_string(),
        "--disable-slash-commands".to_string(),
        "--print-timeout".to_string(),
        format!("{timeout_secs}s"),
    ];

    if let Some(model) = cfg
        .model
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        args.push("--model".to_string());
        args.push(model.to_string());
    }

    args.push(format!("--print={prompt}"));
    args
}

fn is_auth_prompt(text: &str) -> bool {
    text.contains("Authentication required.")
        && (text.contains("accounts.google.com/o/oauth2/auth")
            || text.contains("Waiting for authentication"))
}

pub async fn run_headless_prompt(
    cfg: &AgyCliConfig,
    req: &AiRequest,
) -> Result<AiResponse, AppError> {
    let prompt = format_prompt_from_messages(&req.messages)?;
    let timeout_secs = cfg.timeout_secs.clamp(5, 180);
    let args = build_agy_print_args(cfg, &prompt);

    let started = Instant::now();
    let mut child = Command::new(&cfg.binary)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| AppError::External(format!("failed to launch '{}': {err}", cfg.binary)))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AppError::Internal("agy stdout pipe missing".to_string()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AppError::Internal("agy stderr pipe missing".to_string()))?;

    let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs + 5);
    let mut stdout_lines = BufReader::new(stdout).lines();
    let mut stderr_lines = BufReader::new(stderr).lines();
    let mut stdout_acc = String::new();
    let mut stderr_acc = String::new();
    let mut stdout_done = false;
    let mut stderr_done = false;
    let mut needs_login = false;

    while !(stdout_done && stderr_done) {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => {
                let _ = child.kill().await;
                return Err(AppError::External(format!(
                    "Antigravity CLI timed out after {timeout_secs}s"
                )));
            }
            res = stdout_lines.next_line(), if !stdout_done => {
                match res {
                    Ok(Some(line)) => {
                        if !stdout_acc.is_empty() {
                            stdout_acc.push('\n');
                        }
                        stdout_acc.push_str(&line);
                        if is_auth_prompt(&stdout_acc) {
                            needs_login = true;
                            let _ = child.kill().await;
                            break;
                        }
                    }
                    Ok(None) => stdout_done = true,
                    Err(err) => {
                        let _ = child.kill().await;
                        return Err(AppError::External(format!(
                            "failed reading Antigravity CLI stdout: {err}"
                        )));
                    }
                }
            }
            res = stderr_lines.next_line(), if !stderr_done => {
                match res {
                    Ok(Some(line)) => {
                        if stderr_acc.len() < 16 * 1024 {
                            if !stderr_acc.is_empty() {
                                stderr_acc.push('\n');
                            }
                            stderr_acc.push_str(&line);
                        }
                        if is_auth_prompt(&stderr_acc) {
                            needs_login = true;
                            let _ = child.kill().await;
                            break;
                        }
                    }
                    Ok(None) => stderr_done = true,
                    Err(err) => {
                        let _ = child.kill().await;
                        return Err(AppError::External(format!(
                            "failed reading Antigravity CLI stderr: {err}"
                        )));
                    }
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|err| AppError::External(format!("failed waiting for '{}': {err}", cfg.binary)))?;

    if needs_login
        || stdout_acc.contains("Authentication required.")
        || stderr_acc.contains("Authentication required.")
        || stderr_acc.contains("Please sign in to view available models")
    {
        return Err(AppError::External(
            "Antigravity CLI is not signed in. Open a terminal and run 'agy' once to sign in with your Google account, then retry."
                .to_string(),
        ));
    }

    if !status.success() {
        let detail = if !stderr_acc.trim().is_empty() {
            stderr_acc.trim().chars().take(240).collect::<String>()
        } else if !stdout_acc.trim().is_empty() {
            stdout_acc.trim().chars().take(240).collect::<String>()
        } else {
            format!("exit status {status}")
        };
        return Err(AppError::External(format!(
            "Antigravity CLI failed: {detail}"
        )));
    }

    let content = stdout_acc.trim().to_string();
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
        let args = build_agy_print_args(&cfg, &prompt);
        assert_eq!(args[0], "--output-format");
        assert_eq!(args[1], "text");
        assert!(args.iter().any(|a| a.starts_with("--print=")));
        assert!(!args.iter().any(|a| a == "--print"));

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
