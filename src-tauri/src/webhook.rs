use crate::models::WebhookEventPayload;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct WebhookServerState {
    pub tx: UnboundedSender<WebhookEventPayload>,
    pub auth_token: Arc<std::sync::RwLock<Option<String>>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookAck {
    pub ok: bool,
    pub received: String,
}

pub fn build_router(state: WebhookServerState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(health_handler))
        .route("/event", post(event_handler))
        .layer(cors)
        .with_state(state)
}

async fn health_handler() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "pet-for-vibecoder-sanity"
    }))
}

async fn event_handler(
    State(state): State<WebhookServerState>,
    headers: HeaderMap,
    Json(payload): Json<WebhookEventPayload>,
) -> Result<Json<WebhookAck>, (StatusCode, Json<Value>)> {
    if let Ok(guard) = state.auth_token.read() {
        if let Some(expected) = guard.as_ref().filter(|t| !t.trim().is_empty()) {
            let provided = headers
                .get("x-pet-token")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if provided != expected {
                return Err((
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "ok": false, "error": "Invalid X-Pet-Token" })),
                ));
            }
        }
    }

    let source = payload.source.clone();
    state.tx.send(payload).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": "Event channel closed" })),
        )
    })?;

    Ok(Json(WebhookAck {
        ok: true,
        received: source,
    }))
}

pub fn spawn_webhook_server(port: u16, state: WebhookServerState) {
    tokio::spawn(async move {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let router = build_router(state);
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                let _ = axum::serve(listener, router).await;
            }
            Err(err) => {
                eprintln!("[VibePet] Failed binding local webhook on {addr}: {err}");
            }
        }
    });
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HookPresets {
    pub endpoint_url: String,
    pub claude_settings_path: String,
    pub claude_settings_json: String,
    pub powershell_snippet: String,
    pub bash_snippet: String,
}

pub fn claude_settings_default_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".claude")
        .join("settings.json")
}

fn build_hook_cmd(port: u16, token: Option<&str>, event: &str, message: &str) -> String {
    let token_header = match token.filter(|t| !t.trim().is_empty()) {
        Some(t) => format!(" -H \"X-Pet-Token: {t}\""),
        None => String::new(),
    };
    format!(
        "curl -s -X POST http://127.0.0.1:{port}/event -H \"Content-Type: application/json\"{token_header} -d \"{{\\\"source\\\":\\\"claude-code\\\",\\\"event\\\":\\\"{event}\\\",\\\"message\\\":\\\"{message}\\\"}}\" > /dev/null 2>&1 || true"
    )
}

pub fn generate_hook_presets(port: u16, token: Option<&str>) -> HookPresets {
    let endpoint_url = format!("http://127.0.0.1:{port}/event");
    let claude_path = claude_settings_default_path();

    let snippet = json!({
        "hooks": {
            "UserPromptSubmit": [{
                "hooks": [{
                    "type": "command",
                    "command": build_hook_cmd(port, token, "thinking", "Claude Code is thinking...")
                }]
            }],
            "Stop": [{
                "hooks": [{
                    "type": "command",
                    "command": build_hook_cmd(port, token, "done", "Claude Code finished!")
                }]
            }],
            "Notification": [{
                "hooks": [{
                    "type": "command",
                    "command": build_hook_cmd(port, token, "needs_approval", "Claude Code needs your attention!")
                }]
            }]
        }
    });

    let token_ps = match token.filter(|t| !t.trim().is_empty()) {
        Some(t) => format!(" -Headers @{{ 'X-Pet-Token' = '{t}' }}"),
        None => String::new(),
    };

    let powershell_snippet = format!(
        "function pet-notify($event='done', $msg='Task finished') {{\n  Invoke-RestMethod -Method Post -Uri '{endpoint_url}' -ContentType 'application/json'{token_ps} -Body (@{{ source='cli'; event=$event; message=$msg }} | ConvertTo-Json) | Out-Null\n}}\n# Usage: npm test; if ($LASTEXITCODE -eq 0) {{ pet-notify done 'Tests passed!' }} else {{ pet-notify error 'Tests failed!' }}"
    );

    let token_sh = match token.filter(|t| !t.trim().is_empty()) {
        Some(t) => format!(" -H \"X-Pet-Token: {t}\""),
        None => String::new(),
    };
    let bash_snippet = format!(
        "pet-notify() {{\n  curl -s -X POST '{endpoint_url}' -H 'Content-Type: application/json'{token_sh} -d \"{{\\\"source\\\":\\\"cli\\\",\\\"event\\\":\\\"${{1:-done}}\\\",\\\"message\\\":\\\"${{2:-Done!}}\\\"}}\" >/dev/null\n}}\n# Usage: npm test && pet-notify done 'Tests green!' || pet-notify error 'Tests failed!'"
    );

    HookPresets {
        endpoint_url,
        claude_settings_path: claude_path.to_string_lossy().to_string(),
        claude_settings_json: serde_json::to_string_pretty(&snippet).unwrap_or_default(),
        powershell_snippet,
        bash_snippet,
    }
}

/// Safely merges VibePet hooks into Claude Code's settings.json without clobbering existing keys or hooks.
pub fn install_claude_code_hooks_at(
    settings_path: &Path,
    port: u16,
    token: Option<&str>,
) -> Result<String, String> {
    if let Some(parent) = settings_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create .claude dir: {e}"))?;
    }

    let mut root: Value = if settings_path.exists() {
        let content = fs::read_to_string(settings_path)
            .map_err(|e| format!("Cannot read existing settings.json: {e}"))?;
        if content.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&content)
                .map_err(|e| format!("Existing ~/.claude/settings.json is invalid JSON: {e}"))?
        }
    } else {
        json!({})
    };

    let obj = root
        .as_object_mut()
        .ok_or_else(|| "settings.json root must be a JSON object".to_string())?;

    let hooks_val = obj.entry("hooks").or_insert_with(|| json!({}));
    let hooks_obj = hooks_val
        .as_object_mut()
        .ok_or_else(|| "hooks field must be a JSON object".to_string())?;

    let desired = [
        (
            "UserPromptSubmit",
            build_hook_cmd(port, token, "thinking", "Claude Code is thinking..."),
        ),
        (
            "Stop",
            build_hook_cmd(port, token, "done", "Claude Code finished!"),
        ),
        (
            "Notification",
            build_hook_cmd(port, token, "needs_approval", "Claude Code needs your attention!"),
        ),
    ];

    for (hook_name, cmd) in desired {
        let entry = hooks_obj.entry(hook_name).or_insert_with(|| json!([]));
        let arr = entry
            .as_array_mut()
            .ok_or_else(|| format!("hooks.{hook_name} must be an array"))?;

        // Remove older VibePet entries before appending the latest config
        arr.retain(|item| !item.to_string().contains("127.0.0.1:") || !item.to_string().contains("/event"));

        arr.push(json!({
            "hooks": [{
                "type": "command",
                "command": cmd
            }]
        }));
    }

    let formatted = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Failed serializing settings.json: {e}"))?;
    fs::write(settings_path, formatted)
        .map_err(|e| format!("Failed writing settings.json: {e}"))?;

    Ok(settings_path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tempfile::tempdir;
    use tokio::sync::mpsc;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_and_event_routes_work_and_enforce_optional_token() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let state = WebhookServerState {
            tx,
            auth_token: Arc::new(std::sync::RwLock::new(Some("secret123".into()))),
        };
        let app = build_router(state);

        // Health check succeeds
        let res = app
            .clone()
            .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // Unauthorized without token
        let payload = r#"{"source":"cli","event":"done","message":"Tests passed"}"#;
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/event")
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

        // Authorized with matching token
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/event")
                    .header("content-type", "application/json")
                    .header("x-pet-token", "secret123")
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let ack: WebhookAck = serde_json::from_slice(&body).unwrap();
        assert!(ack.ok);

        let received = rx.recv().await.unwrap();
        assert_eq!(received.source, "cli");
        assert_eq!(received.message.as_deref(), Some("Tests passed"));
    }

    #[test]
    fn claude_hook_installer_preserves_existing_settings() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, r#"{"theme":"dark","hooks":{"PreToolUse":[{"matcher":"Bash"}]}}"#).unwrap();

        install_claude_code_hooks_at(&path, 47890, None).unwrap();
        let updated: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(updated["theme"], "dark");
        assert!(updated["hooks"]["PreToolUse"].is_array());
        assert!(updated["hooks"]["Stop"].is_array());
        assert!(updated["hooks"]["UserPromptSubmit"].is_array());
        assert!(updated["hooks"]["Notification"].is_array());
    }
}
