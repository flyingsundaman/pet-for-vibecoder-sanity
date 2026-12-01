use crate::models::{AiConfig, AiProvider, ChatMessage};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ProviderRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

/// Builds a provider-specific HTTP request payload (pure function for easy unit testing).
pub fn build_provider_request(
    cfg: &AiConfig,
    api_key: Option<&str>,
    system_prompt: &str,
    messages: &[ChatMessage],
) -> Result<ProviderRequest, String> {
    let base = cfg.base_url.trim().trim_end_matches('/');
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return Err("AI Base URL must start with http:// or https://".to_string());
    }

    match cfg.provider {
        AiProvider::OpenaiCompatible => {
            let key = api_key
                .filter(|k| !k.trim().is_empty())
                .ok_or_else(|| "API key required for OpenAI-compatible provider".to_string())?;
            let url = if base.ends_with("/chat/completions") {
                base.to_string()
            } else {
                format!("{base}/chat/completions")
            };
            let mut api_msgs = vec![json!({ "role": "system", "content": system_prompt })];
            for m in messages {
                api_msgs.push(json!({ "role": m.role, "content": m.content }));
            }
            Ok(ProviderRequest {
                url,
                headers: vec![("Authorization".into(), format!("Bearer {key}"))],
                body: json!({
                    "model": cfg.model,
                    "messages": api_msgs,
                    "max_tokens": 180,
                    "temperature": 0.7
                }),
            })
        }
        AiProvider::Anthropic => {
            let key = api_key
                .filter(|k| !k.trim().is_empty())
                .ok_or_else(|| "API key required for Anthropic".to_string())?;
            let url = format!("{base}/v1/messages");
            let api_msgs: Vec<Value> = messages
                .iter()
                .map(|m| json!({ "role": m.role, "content": m.content }))
                .collect();
            Ok(ProviderRequest {
                url,
                headers: vec![
                    ("x-api-key".into(), key.to_string()),
                    ("anthropic-version".into(), "2023-06-01".into()),
                ],
                body: json!({
                    "model": cfg.model,
                    "system": system_prompt,
                    "messages": api_msgs,
                    "max_tokens": 180
                }),
            })
        }
        AiProvider::Gemini => {
            let key = api_key
                .filter(|k| !k.trim().is_empty())
                .ok_or_else(|| "API key required for Gemini".to_string())?;
            // Pass API key in x-goog-api-key header instead of query string so URLs/errors never leak secrets
            let url = if base.contains("aiplatform.googleapis.com") && !base.contains("/models") {
                format!("{base}/v1/publishers/google/models/{}:generateContent", cfg.model)
            } else if base.ends_with(":generateContent") {
                base.to_string()
            } else {
                format!("{base}/v1beta/models/{}:generateContent", cfg.model)
            };
            let contents: Vec<Value> = messages
                .iter()
                .map(|m| {
                    let role = if m.role == "assistant" { "model" } else { "user" };
                    json!({
                        "role": role,
                        "parts": [{ "text": m.content }]
                    })
                })
                .collect();
            Ok(ProviderRequest {
                url,
                headers: vec![("x-goog-api-key".into(), key.to_string())],
                body: json!({
                    "systemInstruction": { "parts": [{ "text": system_prompt }] },
                    "contents": contents,
                    "generationConfig": { "maxOutputTokens": 180 }
                }),
            })
        }
        AiProvider::Ollama => {
            let url = format!("{base}/api/chat");
            let mut api_msgs = vec![json!({ "role": "system", "content": system_prompt })];
            for m in messages {
                api_msgs.push(json!({ "role": m.role, "content": m.content }));
            }
            Ok(ProviderRequest {
                url,
                headers: vec![],
                body: json!({
                    "model": cfg.model,
                    "messages": api_msgs,
                    "stream": false
                }),
            })
        }
    }
}

fn truncate_error_body(raw: String) -> String {
    if raw.chars().count() > 240 {
        let clipped: String = raw.chars().take(240).collect();
        format!("{clipped}...")
    } else {
        raw
    }
}

fn format_network_error(err: reqwest::Error) -> String {
    use std::error::Error as _;
    let stripped = err.without_url();
    let mut parts = vec![stripped.to_string()];
    let mut source = stripped.source();
    while let Some(s) = source {
        let msg = s.to_string();
        if !parts.iter().any(|p| p == &msg) {
            parts.push(msg);
        }
        source = s.source();
    }
    truncate_error_body(parts.join(" -> "))
}

pub fn parse_provider_response(provider: AiProvider, body: &Value) -> Result<String, String> {
    let text = match provider {
        AiProvider::OpenaiCompatible => body
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str()),
        AiProvider::Anthropic => body.pointer("/content/0/text").and_then(|v| v.as_str()),
        AiProvider::Gemini => body
            .pointer("/candidates/0/content/parts/0/text")
            .and_then(|v| v.as_str()),
        AiProvider::Ollama => body.pointer("/message/content").and_then(|v| v.as_str()),
    };

    text.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            format!(
                "Unexpected empty response from provider: {}",
                truncate_error_body(body.to_string())
            )
        })
}

pub async fn send_completion(
    cfg: &AiConfig,
    api_key: Option<&str>,
    system_prompt: &str,
    messages: &[ChatMessage],
) -> Result<String, String> {
    let req_spec = build_provider_request(cfg, api_key, system_prompt, messages)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut req = client.post(&req_spec.url).json(&req_spec.body);
    for (k, v) in req_spec.headers {
        req = req.header(k, v);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Network request failed: {}", format_network_error(e)))?;
    let status = resp.status();
    let json_val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid JSON response (HTTP {status}): {}", format_network_error(e)))?;

    if !status.is_success() {
        return Err(format!(
            "Provider returned HTTP {status}: {}",
            truncate_error_body(json_val.to_string())
        ));
    }

    parse_provider_response(cfg.provider, &json_val)
}
