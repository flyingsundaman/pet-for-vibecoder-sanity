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
    #[serde(default)]
    pub pet_care: HashMap<String, PetCareState>,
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
            pet_care: HashMap::new(),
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

fn default_care_level() -> u8 {
    85
}

pub fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PetCareState {
    #[serde(default = "default_care_level")]
    pub hunger: u8,
    #[serde(default = "default_care_level")]
    pub happiness: u8,
    #[serde(default)]
    pub snacks_eaten: u32,
    #[serde(default)]
    pub fetches_played: u32,
    #[serde(default)]
    pub last_updated_unix: u64,
}

impl Default for PetCareState {
    fn default() -> Self {
        Self {
            hunger: 85,
            happiness: 85,
            snacks_eaten: 0,
            fetches_played: 0,
            last_updated_unix: now_unix_secs(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SnackKind {
    Fish,
    Ramen,
    Donut,
    Matcha,
}

impl SnackKind {
    pub fn nutrition(self) -> (u8, u8, &'static str) {
        match self {
            SnackKind::Fish => (28, 8, "Nom nom! Fresh tuna hits the spot!"),
            SnackKind::Ramen => (35, 12, "Slurp! Hot ramen fuel for shipping!"),
            SnackKind::Donut => (18, 18, "Sweet glazed donut — instant dopamine!"),
            SnackKind::Matcha => (15, 15, "Iced matcha boost! Ready to vibe-code!"),
        }
    }
}

impl PetCareState {
    pub fn feed(&mut self, snack: SnackKind, now_secs: u64) -> &'static str {
        let (hunger_gain, mood_gain, reaction) = snack.nutrition();
        self.hunger = self.hunger.saturating_add(hunger_gain).min(100);
        self.happiness = self.happiness.saturating_add(mood_gain).min(100);
        self.snacks_eaten = self.snacks_eaten.saturating_add(1);
        self.last_updated_unix = now_secs;
        reaction
    }

    pub fn pat(&mut self, now_secs: u64) {
        self.happiness = self.happiness.saturating_add(8).min(100);
        self.last_updated_unix = now_secs;
    }

    pub fn complete_fetch(&mut self, now_secs: u64) {
        self.happiness = self.happiness.saturating_add(18).min(100);
        // Gentle energy burn without ever dropping below cozy floor
        self.hunger = self.hunger.saturating_sub(4).max(15);
        self.fetches_played = self.fetches_played.saturating_add(1);
        self.last_updated_unix = now_secs;
    }

    /// Cozy gentle decay: never dies, never punishes busy coders (soft floors 15 hunger / 20 mood).
    /// Returns true if any value changed.
    pub fn apply_cozy_decay(&mut self, now_secs: u64) -> bool {
        if self.last_updated_unix == 0 {
            self.last_updated_unix = now_secs;
            return false;
        }
        let elapsed = now_secs.saturating_sub(self.last_updated_unix);
        let hunger_drop = (elapsed / 240).min(85) as u8;
        let mood_drop = (elapsed / 360).min(80) as u8;
        if hunger_drop == 0 && mood_drop == 0 {
            return false;
        }
        let prev_h = self.hunger;
        let prev_m = self.happiness;
        self.hunger = self.hunger.saturating_sub(hunger_drop).max(15);
        self.happiness = self.happiness.saturating_sub(mood_drop).max(20);
        // Advance timestamp by exact consumed steps so remainder carries over cleanly
        let consumed = (hunger_drop as u64 * 240).max(mood_drop as u64 * 360);
        self.last_updated_unix = self.last_updated_unix.saturating_add(consumed);
        self.hunger != prev_h || self.happiness != prev_m
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToyKind {
    Yarn,
    Star,
    Bubble,
    Ball,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DesktopPropMode {
    Toy,
    Food,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToyPhase {
    Flying,
    Settled,
    Carried,
    Ready,
    Grabbed,
    Eating,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DesktopToyEvent {
    pub active: bool,
    pub owner_instance_id: String,
    pub mode: DesktopPropMode,
    pub toy_kind: ToyKind,
    pub snack_kind: Option<SnackKind>,
    pub phase: ToyPhase,
    /// Center of the toy/food in physical screen coordinates.
    pub x: f64,
    pub y: f64,
    pub floor_y: f64,
    pub home_x: f64,
    pub dpr: f64,
    pub rotation: f64,
    pub bounces: u32,
    /// True only once the toy/food has completed enough flight/bounce so the pet never catches on frame 0.
    pub can_catch: bool,
    /// True when user can grab-and-fling or click-rethrow the toy directly on screen.
    pub interactive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayDragEndedEvent {
    pub instance_id: String,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub moved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayDragMotionEvent {
    pub instance_id: String,
    pub dragging: bool,
    pub tilt_deg: f64,
    pub lifted_high: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PetMotionStateEvent {
    pub instance_id: String,
    pub walking: bool,
    pub facing_left: bool,
    pub falling: bool,
    pub landed: bool,
    pub chasing: bool,
    pub eating: bool,
    pub burst_text: Option<String>,
    pub squish: bool,
}

/// Prevents the frame-0 instant-catch bug by requiring a real visible flight + floor bounce before catch/eat.
pub fn compute_prop_can_catch(
    mode: DesktopPropMode,
    phase: ToyPhase,
    elapsed_ms: u64,
    bounces: u32,
) -> bool {
    match phase {
        ToyPhase::Settled => true,
        ToyPhase::Flying => {
            let min_ms = match mode {
                DesktopPropMode::Toy => 620,
                DesktopPropMode::Food => 380,
            };
            elapsed_ms >= min_ms && bounces >= 1
        }
        ToyPhase::Carried | ToyPhase::Ready | ToyPhase::Grabbed | ToyPhase::Eating => false,
    }
}

/// Gently caps drag release velocity so lifting upward never slams the pet into the top screen edge.
pub fn clamp_drag_release_velocity(vx: f64, vy: f64, dpr: f64) -> (f64, f64) {
    let clean_dpr = if dpr.is_finite() { dpr } else { 1.0 };
    let scale = crate::safety::safe_clamp(clean_dpr, 0.5, 6.0);
    let max_x = 1050.0 * scale;
    let min_up_y = -420.0 * scale;
    let max_down_y = 950.0 * scale;
    (
        crate::safety::safe_clamp(vx, -max_x, max_x),
        crate::safety::safe_clamp(vy, min_up_y, max_down_y),
    )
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

    #[test]
    fn cozy_pet_care_feeds_fetches_and_respects_soft_floors() {
        let mut care = PetCareState {
            hunger: 60,
            happiness: 70,
            snacks_eaten: 0,
            fetches_played: 0,
            last_updated_unix: 1_000,
        };

        let reaction = care.feed(SnackKind::Ramen, 1_100);
        assert!(reaction.contains("ramen"));
        assert_eq!(care.hunger, 95);
        assert_eq!(care.happiness, 82);
        assert_eq!(care.snacks_eaten, 1);

        care.complete_fetch(1_200);
        assert_eq!(care.happiness, 100); // clamped at 100
        assert_eq!(care.hunger, 91); // mild playful energy burn
        assert_eq!(care.fetches_played, 1);

        // Even after 24 hours away, cozy mode never drops below soft floors (15 hunger, 20 mood)
        let changed = care.apply_cozy_decay(1_200 + 86_400);
        assert!(changed);
        assert_eq!(care.hunger, 15);
        assert_eq!(care.happiness, 20);
    }

    #[test]
    fn desktop_prop_never_allows_frame_zero_instant_catch() {
        // Right after throw (t=33ms, 0 bounces): must NOT be catchable!
        assert!(!compute_prop_can_catch(DesktopPropMode::Toy, ToyPhase::Flying, 33, 0));
        // Still mid-first-arc even at 700ms with 0 bounces: must wait for first bounce
        assert!(!compute_prop_can_catch(DesktopPropMode::Toy, ToyPhase::Flying, 700, 0));
        // Bounced quickly at 200ms: still wait for minimum flight time
        assert!(!compute_prop_can_catch(DesktopPropMode::Toy, ToyPhase::Flying, 200, 1));
        // After flying >= 620ms and bouncing at least once: catchable!
        assert!(compute_prop_can_catch(DesktopPropMode::Toy, ToyPhase::Flying, 650, 1));
        // Food settles faster (380ms + 1 bounce)
        assert!(!compute_prop_can_catch(DesktopPropMode::Food, ToyPhase::Flying, 150, 0));
        assert!(compute_prop_can_catch(DesktopPropMode::Food, ToyPhase::Flying, 400, 1));
        // Settled props are always catchable/edible; Ready/Grabbed/Carried are never auto-caught
        assert!(compute_prop_can_catch(DesktopPropMode::Toy, ToyPhase::Settled, 100, 0));
        assert!(!compute_prop_can_catch(DesktopPropMode::Toy, ToyPhase::Ready, 2000, 3));
        assert!(!compute_prop_can_catch(DesktopPropMode::Toy, ToyPhase::Grabbed, 2000, 3));
    }

    #[test]
    fn drag_release_velocity_caps_upward_ceiling_slam() {
        let (vx, vy) = clamp_drag_release_velocity(2400.0, -1400.0, 1.5);
        assert!((vx - 1575.0).abs() < 0.1);
        assert!((vy - (-630.0)).abs() < 0.1);

        let (nx, ny) = clamp_drag_release_velocity(f64::NAN, f64::NEG_INFINITY, f64::NAN);
        assert!(nx.is_finite() && ny.is_finite());
    }
}

