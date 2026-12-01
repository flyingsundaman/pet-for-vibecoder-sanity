use crate::models::{
    ActiveWindowInfo, BindingRule, CustomAgentBinding, PetState, WebhookEventKind,
    WebhookEventPayload,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowEvaluation {
    pub state: PetState,
    pub bubble_text: Option<String>,
    pub is_coding_app: bool,
    pub blacklisted: bool,
    pub matched_rule_id: Option<String>,
}

/// Checks if a window matches any privacy blacklist entry (case-insensitive substring
/// against process name or window title).
pub fn is_window_blacklisted(window: &ActiveWindowInfo, blacklist: &[String]) -> bool {
    let proc_lower = window.process_name.to_lowercase();
    let title_lower = window.window_title.to_lowercase();

    blacklist.iter().any(|entry| {
        let trimmed = entry.trim().to_lowercase();
        if trimmed.is_empty() {
            return false;
        }
        proc_lower.contains(&trimmed) || title_lower.contains(&trimmed)
    })
}

/// Evaluates an active window against the blacklist and user-configured binding rules.
/// Highest priority enabled rule wins; blacklisted apps always return safe Idle state.
pub fn evaluate_active_window(
    window: &ActiveWindowInfo,
    rules: &[BindingRule],
    blacklist: &[String],
) -> WindowEvaluation {
    if is_window_blacklisted(window, blacklist) {
        return WindowEvaluation {
            state: PetState::Idle,
            bubble_text: None,
            is_coding_app: false,
            blacklisted: true,
            matched_rule_id: None,
        };
    }

    let proc_lower = window.process_name.to_lowercase();
    let title_lower = window.window_title.to_lowercase();

    let mut matching: Vec<&BindingRule> = rules
        .iter()
        .filter(|rule| {
            if !rule.enabled {
                return false;
            }
            let target_proc = rule.r#match.process_name.trim().to_lowercase();
            let proc_matches = if target_proc.is_empty() || target_proc == "*" {
                true
            } else {
                proc_lower == target_proc || proc_lower.contains(&target_proc)
            };

            if !proc_matches {
                return false;
            }

            match &rule.r#match.title_contains {
                Some(sub) if !sub.trim().is_empty() => {
                    title_lower.contains(&sub.trim().to_lowercase())
                }
                _ => true,
            }
        })
        .collect();

    matching.sort_by_key(|a| std::cmp::Reverse(a.priority));

    if let Some(best) = matching.first() {
        WindowEvaluation {
            state: best.action.state,
            bubble_text: best.action.bubble_text.clone(),
            is_coding_app: best.is_coding_app,
            blacklisted: false,
            matched_rule_id: Some(best.id.clone()),
        }
    } else {
        WindowEvaluation {
            state: PetState::Idle,
            bubble_text: None,
            is_coding_app: false,
            blacklisted: false,
            matched_rule_id: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookEvaluation {
    pub state: PetState,
    pub bubble_text: Option<String>,
    pub chime_kind: Option<String>,
    pub event_key: &'static str,
}

pub fn evaluate_webhook_event(
    payload: &WebhookEventPayload,
    custom_agents: &[CustomAgentBinding],
) -> WebhookEvaluation {
    let source_lower = payload.source.trim().to_lowercase();
    let matched_agent = custom_agents.iter().find(|a| {
        a.enabled && {
            let key = a.source_key.trim().to_lowercase();
            !key.is_empty() && (source_lower == key || source_lower.contains(&key))
        }
    });

    let apply_prefix = |msg: Option<String>| -> Option<String> {
        let prefix = matched_agent
            .and_then(|a| a.bubble_prefix.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        match (prefix, msg) {
            (Some(p), Some(m)) if !m.trim().is_empty() && !m.starts_with(p) => {
                Some(format!("{p} {m}"))
            }
            (_, other) => other,
        }
    };

    match payload.event {
        WebhookEventKind::Thinking => WebhookEvaluation {
            state: matched_agent
                .map(|a| a.thinking_state)
                .unwrap_or(PetState::Thinking),
            bubble_text: apply_prefix(payload.message.clone()),
            chime_kind: None,
            event_key: "thinking",
        },
        WebhookEventKind::Done => WebhookEvaluation {
            state: matched_agent
                .map(|a| a.done_state)
                .unwrap_or(PetState::Celebrate),
            bubble_text: apply_prefix(payload.message.clone()),
            chime_kind: Some("done".into()),
            event_key: "done",
        },
        WebhookEventKind::Error => WebhookEvaluation {
            state: matched_agent
                .map(|a| a.error_state)
                .unwrap_or(PetState::Error),
            bubble_text: apply_prefix(payload.message.clone()),
            chime_kind: Some("error".into()),
            event_key: "error",
        },
        WebhookEventKind::NeedsApproval => WebhookEvaluation {
            state: matched_agent
                .map(|a| a.approval_state)
                .unwrap_or(PetState::Talk),
            bubble_text: apply_prefix(payload.message.clone()),
            chime_kind: Some("approval".into()),
            event_key: "needs_approval",
        },
        WebhookEventKind::Custom => WebhookEvaluation {
            state: payload.custom_state.unwrap_or(PetState::Talk),
            bubble_text: apply_prefix(payload.message.clone()),
            chime_kind: Some("done".into()),
            event_key: "custom",
        },
    }
}

/// Returns true if an active pet slot should react to a webhook event from `event_source`.
pub fn slot_matches_source(bound_source: &str, event_source: &str) -> bool {
    let b = bound_source.trim().to_lowercase();
    if b.is_empty() || b == "all" || b == "*" {
        return true;
    }
    let s = event_source.trim().to_lowercase();
    s == b || s.contains(&b) || b.contains(&s)
}

/// Returns true if an active pet slot should react to an active OS window change.
pub fn slot_matches_window(bound_source: &str, window: &ActiveWindowInfo) -> bool {
    let b = bound_source.trim().to_lowercase();
    if b.is_empty() || b == "all" || b == "*" {
        return true;
    }
    let proc_lower = window.process_name.to_lowercase();
    let title_lower = window.window_title.to_lowercase();
    let keyword = match b.as_str() {
        "claude-code" | "claude_code" => "claude",
        "gemini-cli" | "gemini_cli" => "gemini",
        other => other,
    };
    proc_lower.contains(keyword) || title_lower.contains(keyword)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        default_binding_rules, default_blacklist, default_custom_agents, RuleAction, RuleMatch,
    };

    #[test]
    fn blacklist_overrides_any_rule() {
        let rules = default_binding_rules();
        let blacklist = default_blacklist();
        let win = ActiveWindowInfo {
            process_name: "Code.exe".into(),
            window_title: "1Password - Incognito Vault".into(),
            is_fullscreen: false,
        };
        let eval = evaluate_active_window(&win, &rules, &blacklist);
        assert!(eval.blacklisted);
        assert_eq!(eval.state, PetState::Idle);
        assert!(!eval.is_coding_app);
    }

    #[test]
    fn highest_priority_title_rule_wins_over_generic_process_rule() {
        let mut rules = default_binding_rules();
        rules.push(BindingRule {
            id: "rule-vscode-debug".into(),
            name: "VS Code Debugging".into(),
            enabled: true,
            is_coding_app: true,
            r#match: RuleMatch {
                process_name: "Code.exe".into(),
                title_contains: Some("Debug".into()),
            },
            action: RuleAction {
                state: PetState::Thinking,
                bubble_text: Some("Debugging mode!".into()),
                sfx: None,
            },
            priority: 50,
        });

        let win = ActiveWindowInfo {
            process_name: "code.exe".into(),
            window_title: "app.ts - Debug Console - Visual Studio Code".into(),
            is_fullscreen: false,
        };
        let eval = evaluate_active_window(&win, &rules, &[]);
        assert_eq!(eval.state, PetState::Thinking);
        assert_eq!(eval.matched_rule_id.as_deref(), Some("rule-vscode-debug"));
        assert_eq!(eval.bubble_text.as_deref(), Some("Debugging mode!"));
    }

    #[test]
    fn webhook_event_applies_custom_agent_binding_override() {
        let mut agents = default_custom_agents();
        agents[0].thinking_state = PetState::Walk; // Antigravity custom override
        let payload = WebhookEventPayload {
            source: "antigravity".into(),
            event: WebhookEventKind::Thinking,
            message: Some("Planning refactor...".into()),
            ask_ai: false,
            custom_state: None,
        };
        let res = evaluate_webhook_event(&payload, &agents);
        assert_eq!(res.state, PetState::Walk);
        assert_eq!(
            res.bubble_text.as_deref(),
            Some("[Antigravity] Planning refactor...")
        );
    }

    #[test]
    fn multi_pet_slots_route_by_agent_source_and_window() {
        assert!(slot_matches_source("all", "codex"));
        assert!(slot_matches_source("codex", "codex"));
        assert!(!slot_matches_source("antigravity", "codex"));

        let agy_win = ActiveWindowInfo {
            process_name: "Antigravity.exe".into(),
            window_title: "Google Antigravity".into(),
            is_fullscreen: false,
        };
        assert!(slot_matches_window("all", &agy_win));
        assert!(slot_matches_window("antigravity", &agy_win));
        assert!(!slot_matches_window("codex", &agy_win));
    }
}
