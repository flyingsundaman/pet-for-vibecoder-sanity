use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetState {
    #[default]
    Idle,
    Walk,
    Coding,
    Thinking,
    Celebrate,
    Error,
    Sleep,
    Talk,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StateAnimation {
    Spritesheet {
        file: String,
        #[serde(rename = "frameWidth")]
        frame_width: u32,
        #[serde(rename = "frameHeight")]
        frame_height: u32,
        frames: u32,
        fps: u32,
        #[serde(default = "default_true")]
        loop_anim: bool,
    },
    Gif {
        file: String,
    },
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PetPersonality {
    pub system_prompt: String,
    #[serde(default)]
    pub canned_responses: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PetManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub author: String,
    #[serde(default = "default_scale")]
    pub default_scale: f32,
    pub personality: PetPersonality,
    pub states: HashMap<String, StateAnimation>,
}

fn default_scale() -> f32 {
    2.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PetSummary {
    pub id: String,
    pub name: String,
    pub author: String,
    pub builtin: bool,
    pub base_dir: Option<String>,
    pub manifest: PetManifest,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RuleMatch {
    pub process_name: String,
    pub title_contains: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RuleAction {
    pub state: PetState,
    pub bubble_text: Option<String>,
    pub sfx: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BindingRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub is_coding_app: bool,
    pub r#match: RuleMatch,
    pub action: RuleAction,
    pub priority: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    OpenaiCompatible,
    Anthropic,
    Gemini,
    Ollama,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    pub enabled: bool,
    pub provider: AiProvider,
    pub base_url: String,
    pub model: String,
    pub max_requests_per_hour: u32,
    pub proactive_cooldown_secs: u64,
    pub custom_system_prompt: Option<String>,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: AiProvider::Ollama,
            base_url: "http://localhost:11434".to_string(),
            model: "llama3.2".to_string(),
            max_requests_per_hour: 30,
            proactive_cooldown_secs: 300,
            custom_system_prompt: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SanityConfig {
    pub break_interval_mins: u32,
    pub break_reset_idle_mins: u32,
    pub dnd_manual: bool,
    pub auto_quiet_fullscreen: bool,
    pub sound_enabled: bool,
    pub sound_volume: f32,
    pub agent_alerts_enabled: bool,
}

impl Default for SanityConfig {
    fn default() -> Self {
        Self {
            break_interval_mins: 60,
            break_reset_idle_mins: 5,
            dnd_manual: false,
            auto_quiet_fullscreen: true,
            sound_enabled: true,
            sound_volume: 0.45,
            agent_alerts_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WebhookConfig {
    pub port: u16,
    pub auth_token: Option<String>,
}

impl Default for WebhookConfig {
    fn default() -> Self {
        Self {
            port: 47890,
            auth_token: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgentBinding {
    pub id: String,
    pub name: String,
    pub source_key: String,
    pub enabled: bool,
    pub thinking_state: PetState,
    pub done_state: PetState,
    pub error_state: PetState,
    pub approval_state: PetState,
    pub bubble_prefix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActivePetSlot {
    pub instance_id: String,
    pub pet_id: String,
    pub label: String,
    #[serde(default = "default_scale")]
    pub scale: f32,
    /// `"all"` reacts to everything, or bind to `"antigravity"`, `"codex"`, `"claude-code"`, `"cursor"`, `"gemini-cli"`, or any custom source key.
    #[serde(default = "default_bound_source")]
    pub bound_source: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_bound_source() -> String {
    "all".to_string()
}

pub fn default_active_pets() -> Vec<ActivePetSlot> {
    vec![ActivePetSlot {
        instance_id: "primary".into(),
        pet_id: "vibe-cat-default".into(),
        label: "Byte (All)".into(),
        scale: 2.0,
        bound_source: "all".into(),
        enabled: true,
    }]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub onboarding_completed: bool,
    pub active_pet_id: String,
    pub pet_scale: f32,
    pub overlay_visible: bool,
    #[serde(default = "default_true")]
    pub gravity_enabled: bool,
    #[serde(default = "default_true")]
    pub roaming_enabled: bool,
    pub hotkey: String,
    pub launch_at_login: bool,
    #[serde(default = "default_active_pets")]
    pub active_pets: Vec<ActivePetSlot>,
    pub rules: Vec<BindingRule>,
    #[serde(default = "default_custom_agents")]
    pub custom_agents: Vec<CustomAgentBinding>,
    pub blacklist: Vec<String>,
    pub ai: AiConfig,
    pub sanity: SanityConfig,
    pub webhook: WebhookConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            onboarding_completed: false,
            active_pet_id: "vibe-cat-default".to_string(),
            pet_scale: 2.0,
            overlay_visible: true,
            gravity_enabled: true,
            roaming_enabled: true,
            hotkey: "CommandOrControl+Shift+P".to_string(),
            launch_at_login: false,
            active_pets: default_active_pets(),
            rules: default_binding_rules(),
            custom_agents: default_custom_agents(),
            blacklist: default_blacklist(),
            ai: AiConfig::default(),
            sanity: SanityConfig::default(),
            webhook: WebhookConfig::default(),
        }
    }
}

pub fn default_custom_agents() -> Vec<CustomAgentBinding> {
    vec![
        CustomAgentBinding {
            id: "agent-antigravity".into(),
            name: "Antigravity".into(),
            source_key: "antigravity".into(),
            enabled: true,
            thinking_state: PetState::Thinking,
            done_state: PetState::Celebrate,
            error_state: PetState::Error,
            approval_state: PetState::Talk,
            bubble_prefix: Some("[Antigravity]".into()),
        },
        CustomAgentBinding {
            id: "agent-codex".into(),
            name: "OpenAI Codex".into(),
            source_key: "codex".into(),
            enabled: true,
            thinking_state: PetState::Thinking,
            done_state: PetState::Celebrate,
            error_state: PetState::Error,
            approval_state: PetState::Talk,
            bubble_prefix: Some("[Codex]".into()),
        },
        CustomAgentBinding {
            id: "agent-claude".into(),
            name: "Claude Code".into(),
            source_key: "claude-code".into(),
            enabled: true,
            thinking_state: PetState::Thinking,
            done_state: PetState::Celebrate,
            error_state: PetState::Error,
            approval_state: PetState::Talk,
            bubble_prefix: Some("[Claude]".into()),
        },
    ]
}

pub fn default_binding_rules() -> Vec<BindingRule> {
    vec![
        BindingRule {
            id: "rule-antigravity".into(),
            name: "Google Antigravity".into(),
            enabled: true,
            is_coding_app: true,
            r#match: RuleMatch {
                process_name: "Antigravity.exe".into(),
                title_contains: None,
            },
            action: RuleAction {
                state: PetState::Coding,
                bubble_text: None,
                sfx: None,
            },
            priority: 25,
        },
        BindingRule {
            id: "rule-codex-term".into(),
            name: "Codex CLI (Terminal)".into(),
            enabled: true,
            is_coding_app: true,
            r#match: RuleMatch {
                process_name: "*".into(),
                title_contains: Some("codex".into()),
            },
            action: RuleAction {
                state: PetState::Coding,
                bubble_text: None,
                sfx: None,
            },
            priority: 22,
        },
        BindingRule {
            id: "rule-vscode".into(),
            name: "VS Code".into(),
            enabled: true,
            is_coding_app: true,
            r#match: RuleMatch {
                process_name: "Code.exe".into(),
                title_contains: None,
            },
            action: RuleAction {
                state: PetState::Coding,
                bubble_text: None,
                sfx: None,
            },
            priority: 20,
        },
        BindingRule {
            id: "rule-cursor".into(),
            name: "Cursor".into(),
            enabled: true,
            is_coding_app: true,
            r#match: RuleMatch {
                process_name: "Cursor.exe".into(),
                title_contains: None,
            },
            action: RuleAction {
                state: PetState::Coding,
                bubble_text: None,
                sfx: None,
            },
            priority: 20,
        },
        BindingRule {
            id: "rule-windsurf".into(),
            name: "Windsurf".into(),
            enabled: true,
            is_coding_app: true,
            r#match: RuleMatch {
                process_name: "Windsurf.exe".into(),
                title_contains: None,
            },
            action: RuleAction {
                state: PetState::Coding,
                bubble_text: None,
                sfx: None,
            },
            priority: 20,
        },
        BindingRule {
            id: "rule-terminal".into(),
            name: "Windows Terminal".into(),
            enabled: true,
            is_coding_app: true,
            r#match: RuleMatch {
                process_name: "WindowsTerminal.exe".into(),
                title_contains: None,
            },
            action: RuleAction {
                state: PetState::Coding,
                bubble_text: None,
                sfx: None,
            },
            priority: 15,
        },
        BindingRule {
            id: "rule-zed".into(),
            name: "Zed Editor".into(),
            enabled: true,
            is_coding_app: true,
            r#match: RuleMatch {
                process_name: "zed.exe".into(),
                title_contains: None,
            },
            action: RuleAction {
                state: PetState::Coding,
                bubble_text: None,
                sfx: None,
            },
            priority: 18,
        },
    ]
}

pub fn default_blacklist() -> Vec<String> {
    vec![
        "1Password.exe".into(),
        "KeePassXC.exe".into(),
        "Bitwarden.exe".into(),
        "InPrivate".into(),
        "Incognito".into(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveWindowInfo {
    pub process_name: String,
    pub window_title: String,
    pub is_fullscreen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunningAppInfo {
    pub process_name: String,
    pub window_title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WebhookEventKind {
    Thinking,
    Done,
    Error,
    NeedsApproval,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebhookEventPayload {
    pub source: String,
    pub event: WebhookEventKind,
    pub message: Option<String>,
    #[serde(default)]
    pub ask_ai: bool,
    pub custom_state: Option<PetState>,
}

fn default_instance_id() -> String {
    "primary".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PetRuntimeStatus {
    #[serde(default = "default_instance_id")]
    pub instance_id: String,
    pub state: PetState,
    pub bubble_text: Option<String>,
    pub play_chime: bool,
    pub chime_kind: Option<String>,
    pub active_app: Option<String>,
    pub dnd_active: bool,
    pub coding_streak_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatResponse {
    pub reply: String,
    pub used_fallback: bool,
    pub remaining_hourly_budget: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayHitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub fn default_sprite_hit_rect() -> OverlayHitRect {
    OverlayHitRect {
        x: 96.0,
        y: 204.0,
        width: 128.0,
        height: 128.0,
    }
}

/// Returns true iff logical cursor `(lx, ly)` lies within any active interactive DOM rect.
pub fn point_in_hit_rects(lx: f64, ly: f64, rects: &[OverlayHitRect], pad: f64) -> bool {
    rects.iter().any(|r| {
        r.width > 0.0
            && r.height > 0.0
            && lx >= r.x - pad
            && lx <= r.x + r.width + pad
            && ly >= r.y - pad
            && ly <= r.y + r.height + pad
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_area_above_pet_is_click_through_while_sprite_and_menu_are_interactive() {
        let sprite = default_sprite_hit_rect();
        // Empty transparent area above the pet (e.g. WhatsApp message box) -> NOT interactive
        assert!(!point_in_hit_rects(160.0, 120.0, &[sprite], 4.0));
        // Left/right empty margins beside pet -> NOT interactive
        assert!(!point_in_hit_rects(20.0, 260.0, &[sprite], 4.0));
        assert!(!point_in_hit_rects(300.0, 260.0, &[sprite], 4.0));
        // Directly on the pet sprite -> interactive
        assert!(point_in_hit_rects(160.0, 260.0, &[sprite], 4.0));

        // When quick menu mounts directly above sprite, hovering menu stays interactive
        let menu = OverlayHitRect {
            x: 92.0,
            y: 162.0,
            width: 136.0,
            height: 42.0,
        };
        assert!(point_in_hit_rects(150.0, 180.0, &[sprite, menu], 4.0));
        // Space still above the menu remains click-through
        assert!(!point_in_hit_rects(150.0, 80.0, &[sprite, menu], 4.0));
    }
}

