pub mod keychain;
pub mod providers;

use crate::models::{AiConfig, AiProvider, ChatMessage, ChatResponse, PetManifest};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct AiBudgetGuard {
    timestamps: VecDeque<Instant>,
    last_proactive: Option<Instant>,
    fallback_idx: usize,
}

impl Default for AiBudgetGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl AiBudgetGuard {
    pub fn new() -> Self {
        Self {
            timestamps: VecDeque::new(),
            last_proactive: None,
            fallback_idx: 0,
        }
    }

    fn prune(&mut self, now: Instant) {
        let hour = Duration::from_secs(3600);
        while let Some(front) = self.timestamps.front() {
            if now.duration_since(*front) >= hour {
                self.timestamps.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn remaining_budget(&mut self, max_per_hour: u32, now: Instant) -> u32 {
        self.prune(now);
        max_per_hour.saturating_sub(self.timestamps.len() as u32)
    }

    pub fn try_consume(&mut self, max_per_hour: u32, proactive: bool, cooldown_secs: u64, now: Instant) -> bool {
        self.prune(now);
        if self.timestamps.len() as u32 >= max_per_hour {
            return false;
        }
        if proactive {
            if let Some(last) = self.last_proactive {
                if now.duration_since(last) < Duration::from_secs(cooldown_secs) {
                    return false;
                }
            }
            self.last_proactive = Some(now);
        }
        self.timestamps.push_back(now);
        true
    }

    pub fn pick_canned(&mut self, manifest: &PetManifest, key: &str) -> String {
        if let Some(list) = manifest.personality.canned_responses.get(key) {
            if !list.is_empty() {
                let msg = list[self.fallback_idx % list.len()].clone();
                self.fallback_idx += 1;
                return msg;
            }
        }
        if let Some(list) = manifest.personality.canned_responses.get("chat_fallback") {
            if !list.is_empty() {
                let msg = list[self.fallback_idx % list.len()].clone();
                self.fallback_idx += 1;
                return msg;
            }
        }
        "Stay steady — one small step at a time.".into()
    }
}

pub fn build_context_system_prompt(
    cfg: &AiConfig,
    manifest: &PetManifest,
    active_app: Option<&str>,
    last_event: Option<&str>,
    blacklisted: bool,
) -> String {
    let base = cfg
        .custom_system_prompt
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&manifest.personality.system_prompt);

    let mut ctx = String::from(base);
    ctx.push_str("\n\nRuntime Context (text-only):");
    if blacklisted {
        ctx.push_str("\n- Active app: [private/redacted]");
    } else if let Some(app) = active_app {
        ctx.push_str(&format!("\n- Active app: {app}"));
    }
    if let Some(ev) = last_event {
        ctx.push_str(&format!("\n- Latest coding agent event: {ev}"));
    }
    ctx
}

pub async fn chat_with_pet(
    cfg: &AiConfig,
    manifest: &PetManifest,
    history: &[ChatMessage],
    active_app: Option<&str>,
    last_event: Option<&str>,
    blacklisted: bool,
    guard: &mut AiBudgetGuard,
) -> ChatResponse {
    let now = Instant::now();
    let api_key = keychain::get_api_key(cfg.provider);
    let key_ready = cfg.provider == AiProvider::Ollama || api_key.is_some();

    if !cfg.enabled || !key_ready {
        return ChatResponse {
            reply: guard.pick_canned(manifest, "chat_fallback"),
            used_fallback: true,
            remaining_hourly_budget: guard.remaining_budget(cfg.max_requests_per_hour, now),
        };
    }

    if !guard.try_consume(cfg.max_requests_per_hour, false, cfg.proactive_cooldown_secs, now) {
        return ChatResponse {
            reply: "Hourly AI budget reached — switching to zero-token rubber-duck mode for now!".into(),
            used_fallback: true,
            remaining_hourly_budget: 0,
        };
    }

    let system_prompt =
        build_context_system_prompt(cfg, manifest, active_app, last_event, blacklisted);
    // Keep last 6 turns to bound token usage
    let recent: Vec<ChatMessage> = history
        .iter()
        .rev()
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    match providers::send_completion(cfg, api_key.as_deref(), &system_prompt, &recent).await {
        Ok(reply) => ChatResponse {
            reply,
            used_fallback: false,
            remaining_hourly_budget: guard.remaining_budget(cfg.max_requests_per_hour, Instant::now()),
        },
        Err(err) => ChatResponse {
            reply: format!("{} (Offline fallback: {})", guard.pick_canned(manifest, "chat_fallback"), err),
            used_fallback: true,
            remaining_hourly_budget: guard.remaining_budget(cfg.max_requests_per_hour, Instant::now()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::petpack::builtin_default_manifest;

    #[test]
    fn enforces_hourly_budget_and_proactive_cooldown() {
        let mut guard = AiBudgetGuard::new();
        let t0 = Instant::now();
        assert!(guard.try_consume(2, true, 300, t0));
        // Second proactive within 300s is blocked
        assert!(!guard.try_consume(2, true, 300, t0 + Duration::from_secs(60)));
        // Interactive user chat is allowed
        assert!(guard.try_consume(2, false, 300, t0 + Duration::from_secs(61)));
        // Hourly budget (2) exhausted
        assert!(!guard.try_consume(2, false, 300, t0 + Duration::from_secs(62)));
        // Budget recovers after 1 hour
        assert!(guard.try_consume(2, true, 300, t0 + Duration::from_secs(3601)));
    }

    #[test]
    fn redacts_blacklisted_app_in_system_prompt() {
        let cfg = AiConfig::default();
        let manifest = builtin_default_manifest();
        let prompt =
            build_context_system_prompt(&cfg, &manifest, Some("1Password.exe"), None, true);
        assert!(prompt.contains("[private/redacted]"));
        assert!(!prompt.contains("1Password.exe"));
    }

    #[test]
    fn builds_valid_requests_for_all_four_providers() {
        let msgs = vec![ChatMessage {
            role: "user".into(),
            content: "Why does borrow checker hate me?".into(),
        }];

        let openai_cfg = AiConfig {
            provider: AiProvider::OpenaiCompatible,
            base_url: "https://api.openai.com/v1".into(),
            model: "gpt-4o-mini".into(),
            ..AiConfig::default()
        };
        let req = providers::build_provider_request(&openai_cfg, Some("sk-test"), "sys", &msgs).unwrap();
        assert_eq!(req.url, "https://api.openai.com/v1/chat/completions");

        let anthropic_cfg = AiConfig {
            provider: AiProvider::Anthropic,
            base_url: "https://api.anthropic.com".into(),
            model: "claude-haiku-5-5".into(),
            ..AiConfig::default()
        };
        let req = providers::build_provider_request(&anthropic_cfg, Some("sk-ant"), "sys", &msgs).unwrap();
        assert_eq!(req.url, "https://api.anthropic.com/v1/messages");

        let claude_thinking_response = serde_json::json!({
            "content": [
                { "type": "thinking", "thinking": "Internal thought..." },
                { "type": "text", "text": "Connected!" }
            ]
        });
        assert_eq!(
            providers::parse_provider_response(AiProvider::Anthropic, &claude_thinking_response)
                .unwrap(),
            "Connected!"
        );

        let gemini_cfg = AiConfig {
            provider: AiProvider::Gemini,
            base_url: "https://generativelanguage.googleapis.com".into(),
            model: "gemini-3.5-flash-lite".into(),
            ..AiConfig::default()
        };
        let req = providers::build_provider_request(&gemini_cfg, Some("gem-key"), "sys", &msgs).unwrap();
        assert!(req.url.contains("gemini-3.5-flash-lite:generateContent"));
        assert!(!req.url.contains("gem-key"), "Gemini API key must never appear in URL");
        assert!(req
            .headers
            .iter()
            .any(|(k, v)| k == "x-goog-api-key" && v == "gem-key"));
        assert_eq!(
            req.body
                .pointer("/generationConfig/thinkingConfig/thinkingLevel")
                .and_then(|v| v.as_str()),
            Some("LOW")
        );

        let thinking_response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [
                        { "thought": true, "text": "Internal reasoning..." },
                        { "text": "Connected!" }
                    ]
                }
            }]
        });
        assert_eq!(
            providers::parse_provider_response(AiProvider::Gemini, &thinking_response).unwrap(),
            "Connected!"
        );

        let bad_url_cfg = AiConfig {
            base_url: "file:///etc/passwd".into(),
            ..AiConfig::default()
        };
        assert!(providers::build_provider_request(&bad_url_cfg, None, "sys", &msgs).is_err());

        let ollama_cfg = AiConfig::default();
        let req = providers::build_provider_request(&ollama_cfg, None, "sys", &msgs).unwrap();
        assert_eq!(req.url, "http://localhost:11434/api/chat");
    }
}
