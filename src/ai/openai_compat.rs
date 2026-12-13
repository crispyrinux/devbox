use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::error::AppError;

use super::{AiMessage, AiRequest, AiResponse};

#[derive(Debug, Clone)]
pub struct OpenAiConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
}

#[derive(Serialize)]
struct ChatCompletionPayload<'a> {
    model: &'a str,
    messages: &'a [AiMessage],
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    model: Option<String>,
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatChoiceMessage,
}

#[derive(Deserialize)]
struct ChatChoiceMessage {
    content: Option<serde_json::Value>,
}

pub async fn complete_chat(
    http: &reqwest::Client,
    cfg: &OpenAiConfig,
    req: &AiRequest,
) -> Result<AiResponse, AppError> {
    let endpoint = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
    let payload = ChatCompletionPayload {
        model: &cfg.model,
        messages: &req.messages,
        max_tokens: req.max_tokens,
        temperature: req.temperature,
    };

    let started = Instant::now();
    let mut request = http
        .post(&endpoint)
        .timeout(Duration::from_secs(60))
        .json(&payload);

    if let Some(key) = cfg
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        request = request.bearer_auth(key);
    }

    let response = request
        .send()
        .await
        .map_err(|err| AppError::External(format!("OpenAI-compatible request failed: {err}")))?;

    let status = response.status();
    let body_text = response.text().await.unwrap_or_default();

    if !status.is_success() {
        let detail = extract_error_detail(&body_text);
        return Err(AppError::External(format!(
            "AI provider returned HTTP {}: {}",
            status.as_u16(),
            detail
        )));
    }

    let parsed: ChatCompletionResponse = serde_json::from_str(&body_text)
        .map_err(|err| AppError::External(format!("invalid JSON from AI provider: {err}")))?;

    let content = parsed
        .choices
        .into_iter()
        .next()
        .and_then(|choice| choice.message.content)
        .and_then(extract_message_text)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::External("AI provider returned no text completion choices".to_string())
        })?;

    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(AiResponse {
        provider: "openai_compat".to_string(),
        model: parsed.model.unwrap_or_else(|| cfg.model.clone()),
        content,
        latency_ms,
    })
}

fn extract_message_text(value: serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) => Some(s.trim().to_string()),
        serde_json::Value::Array(parts) => {
            let mut combined = String::new();
            for part in parts {
                if let Some(text) = part.get("text").and_then(|v| v.as_str()) {
                    if !combined.is_empty() {
                        combined.push('\n');
                    }
                    combined.push_str(text);
                }
            }
            let trimmed = combined.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        _ => None,
    }
}

fn extract_error_detail(body: &str) -> String {
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(msg) = json
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
        {
            return truncate_snippet(msg, 240);
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "empty response body".to_string()
    } else {
        truncate_snippet(trimmed, 240)
    }
}

fn truncate_snippet(raw: &str, max_chars: usize) -> String {
    let clean: String = raw.chars().take(max_chars).collect();
    if raw.chars().count() > max_chars {
        format!("{clean}...")
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::AiRole;
    use axum::http::HeaderMap;
    use axum::routing::post;
    use axum::{Json, Router};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn openai_compat_parses_mock_server_completion_and_auth_header() {
        async fn mock_handler(
            headers: HeaderMap,
            Json(payload): Json<serde_json::Value>,
        ) -> Json<serde_json::Value> {
            let auth = headers
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            assert_eq!(auth, "Bearer test-secret-key");
            assert_eq!(payload["model"], "mock-flash");
            Json(serde_json::json!({
                "model": "mock-flash",
                "choices": [{
                    "message": { "role": "assistant", "content": "OK from mock" }
                }]
            }))
        }

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock openai server");
        let port = listener.local_addr().expect("addr").port();
        let app = Router::new().route("/v1/chat/completions", post(mock_handler));
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let http = reqwest::Client::new();
        let cfg = OpenAiConfig {
            base_url: format!("http://127.0.0.1:{port}/v1"),
            model: "mock-flash".to_string(),
            api_key: Some("test-secret-key".to_string()),
        };
        let req = AiRequest {
            messages: vec![AiMessage {
                role: AiRole::User,
                content: "Reply with OK.".to_string(),
            }],
            max_tokens: Some(32),
            temperature: Some(0.0),
        };

        let res = complete_chat(&http, &cfg, &req)
            .await
            .expect("mock openai completion succeeds");
        assert_eq!(res.provider, "openai_compat");
        assert_eq!(res.model, "mock-flash");
        assert_eq!(res.content, "OK from mock");

        server_task.abort();
    }
}
