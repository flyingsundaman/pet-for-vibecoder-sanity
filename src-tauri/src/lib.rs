pub mod ai;
pub mod config;
pub mod integrations;
pub mod models;
pub mod os;
pub mod petpack;
pub mod physics;
pub mod rules;
pub mod safety;
pub mod sanity;
pub mod updater;
pub mod webhook;

use ai::AiBudgetGuard;
use integrations::{IntegrationActionResult, IntegrationStatus};
use models::{
    ActivePetSlot, ActiveWindowInfo, AiProvider, AppConfig, BindingRule, ChatMessage, ChatResponse,
    DesktopPropMode, DesktopToyEvent, OverlayDragEndedEvent, OverlayDragMotionEvent,
    OverlayHitRect, PetCareState, PetManifest, PetMotionStateEvent, PetRuntimeStatus, PetState,
    PetSummary, RuleAction, RuleMatch, RunningAppInfo, SnackKind, ToyKind, ToyPhase,
    WebhookEventKind, WebhookEventPayload,
};
use os::OsPlatformAdapter;
use sanity::SanityTracker;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::mpsc;
use webhook::{HookPresets, WebhookServerState};

const MAX_ACTIVE_PETS: usize = 6;
const TOY_WINDOW_LOGICAL_SIZE: f64 = 84.0;
const TOY_IDLE_DESTROY_SECS: u64 = 45;
pub const SHARED_WEBVIEW2_BROWSER_ARGS: &str = "--process-per-site --renderer-process-limit=1 --disable-background-networking --disable-component-update --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,OptimizationHints,MediaRouter";

fn hide_toy_window_and_mark_idle(app: &AppHandle, state: Option<&AppState>) {
    if let Some(toy_win) = app.get_webview_window("toy") {
        let _ = toy_win.set_ignore_cursor_events(true);
        let _ = toy_win.hide();
    }
    if let Some(s) = state {
        if let Ok(mut guard) = s.toy_hidden_since.lock() {
            *guard = Some(Instant::now());
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct OverlayHitRegion {
    pub rects: Vec<OverlayHitRect>,
    pub force_interactive: bool,
    pub last_ignore: Option<bool>,
    pub outside_ticks: u8,
}

#[derive(Debug, Clone)]
pub struct ActiveOverlayDrag {
    pub instance_id: String,
    pub label: String,
    pub offset_x: f64,
    pub offset_y: f64,
    pub start_cursor_x: f64,
    pub start_cursor_y: f64,
    pub last_x: f64,
    pub last_y: f64,
    pub vx: f64,
    pub vy: f64,
    pub moved: bool,
    pub last_sample_at: Instant,
    pub last_moved_at: Instant,
    pub dpr: f64,
    pub sprite_left_logical: f64,
    pub sprite_right_logical: f64,
    pub sprite_top_logical: f64,
    pub sprite_bottom_logical: f64,
    pub motion_tick: u8,
}

#[derive(Debug, Clone)]
pub struct ActiveDesktopToy {
    pub owner_instance_id: String,
    pub mode: DesktopPropMode,
    pub toy_kind: ToyKind,
    pub snack_kind: Option<SnackKind>,
    pub phase: ToyPhase,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub rotation: f64,
    pub bounces: u32,
    pub home_x: f64,
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub floor_y: f64,
    pub dpr: f64,
    pub spawned_at: Instant,
    pub last_tick_at: Instant,
    pub ready_until: Option<Instant>,
    pub return_started_at: Option<Instant>,
    pub eating_until: Option<Instant>,
    pub grab_start_x: f64,
    pub grab_start_y: f64,
    pub grab_moved: bool,
    pub toy_last_ignore: Option<bool>,
    pub emit_counter: u8,
}

#[derive(Debug, Clone)]
pub struct PetBodyRuntime {
    pub body: physics::PetPhysicsBody,
    pub last_tick_at: Instant,
    pub last_walking: bool,
    pub last_facing_left: bool,
    pub last_falling: bool,
    pub last_chasing: bool,
    pub last_eating: bool,
}

impl ActiveDesktopToy {
    fn to_event(&self, active: bool) -> DesktopToyEvent {
        let elapsed_ms = self.spawned_at.elapsed().as_millis() as u64;
        DesktopToyEvent {
            active,
            owner_instance_id: self.owner_instance_id.clone(),
            mode: self.mode,
            toy_kind: self.toy_kind,
            snack_kind: self.snack_kind,
            phase: self.phase,
            x: self.x,
            y: self.y,
            floor_y: self.floor_y,
            home_x: self.home_x,
            dpr: self.dpr,
            rotation: self.rotation,
            bounces: self.bounces,
            can_catch: models::compute_prop_can_catch(
                self.mode,
                self.phase,
                elapsed_ms,
                self.bounces,
            ),
            interactive: matches!(self.phase, ToyPhase::Ready | ToyPhase::Grabbed),
        }
    }
}

pub struct RuntimeMemory {
    pub current_window: Option<ActiveWindowInfo>,
    pub is_coding_app: bool,
    pub is_blacklisted: bool,
    pub last_event_text: Option<String>,
    pub status: PetRuntimeStatus,
    pub instance_statuses: HashMap<String, PetRuntimeStatus>,
    pub reaction_until: HashMap<String, Instant>,
    pub sanity: SanityTracker,
    pub ai_guard: AiBudgetGuard,
    pub last_hungry_nudge_unix: u64,
}

fn default_status_for(instance_id: &str) -> PetRuntimeStatus {
    PetRuntimeStatus {
        instance_id: instance_id.to_string(),
        state: PetState::Idle,
        bubble_text: None,
        play_chime: false,
        chime_kind: None,
        active_app: None,
        dnd_active: false,
        coding_streak_secs: 0,
    }
}

impl Default for RuntimeMemory {
    fn default() -> Self {
        let mut map = HashMap::new();
        map.insert("primary".to_string(), default_status_for("primary"));
        Self {
            current_window: None,
            is_coding_app: false,
            is_blacklisted: false,
            last_event_text: None,
            status: default_status_for("primary"),
            instance_statuses: map,
            reaction_until: HashMap::new(),
            sanity: SanityTracker::new(),
            ai_guard: AiBudgetGuard::new(),
            last_hungry_nudge_unix: 0,
        }
    }
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub config: RwLock<AppConfig>,
    pub webhook_token: Arc<RwLock<Option<String>>>,
    pub runtime: Mutex<RuntimeMemory>,
    pub os_adapter: Box<dyn OsPlatformAdapter>,
    pub webhook_tx: mpsc::UnboundedSender<WebhookEventPayload>,
    pub overlay_hit_regions: RwLock<HashMap<String, OverlayHitRegion>>,
    pub pet_bodies: Mutex<HashMap<String, PetBodyRuntime>>,
    pub pet_paused: RwLock<HashMap<String, bool>>,
    pub active_drag: Mutex<Option<ActiveOverlayDrag>>,
    pub desktop_toy: Mutex<Option<ActiveDesktopToy>>,
    pub toy_hidden_since: Mutex<Option<Instant>>,
    pub latest_update: Mutex<Option<updater::UpdateInfo>>,
}

fn active_manifest(data_dir: &Path, pet_id: &str) -> PetManifest {
    petpack::list_pets(data_dir)
        .into_iter()
        .find(|p| p.id == pet_id)
        .map(|p| p.manifest)
        .unwrap_or_else(petpack::builtin_default_manifest)
}

fn sanitize_instance_id(raw: &str, idx: usize) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(32)
        .collect();
    if cleaned.is_empty() {
        if idx == 0 {
            "primary".to_string()
        } else {
            format!("pet-{idx}")
        }
    } else {
        cleaned
    }
}

fn effective_slots(cfg: &AppConfig) -> Vec<ActivePetSlot> {
    if cfg.active_pets.is_empty() {
        return vec![ActivePetSlot {
            instance_id: "primary".into(),
            pet_id: cfg.active_pet_id.clone(),
            label: "Primary Pet".into(),
            scale: cfg.pet_scale,
            bound_source: "all".into(),
            enabled: true,
        }];
    }
    cfg.active_pets.iter().take(MAX_ACTIVE_PETS).cloned().collect()
}

fn window_label_for_slot(instance_id: &str) -> String {
    if instance_id == "primary" {
        "overlay".to_string()
    } else {
        format!("overlay-{instance_id}")
    }
}

fn emit_status(app: &AppHandle, status: &PetRuntimeStatus) {
    let _ = app.emit("pet-status-changed", status);
}

/// Synchronizes Tauri desktop overlay windows to match `cfg.active_pets` & `cfg.overlay_visible`.
fn sync_pet_windows(app: &AppHandle, cfg: &AppConfig) {
    let slots = effective_slots(cfg);
    let mut active_labels: HashSet<String> = HashSet::new();

    // Determine primary monitor workArea (above taskbar) for staggered drop-in placement
    let monitor_metrics = app
        .get_webview_window("overlay")
        .and_then(|w| w.current_monitor().ok().flatten())
        .map(|m| (*m.work_area(), m.scale_factor()));

    for (idx, slot) in slots.iter().enumerate() {
        let label = window_label_for_slot(&slot.instance_id);
        let should_show = cfg.overlay_visible && slot.enabled;

        if let Some(win) = app.get_webview_window(&label) {
            if should_show {
                let _ = win.show();
            } else {
                let _ = win.hide();
            }
            active_labels.insert(label);
            continue;
        }

        if !should_show {
            continue;
        }

        // Dynamically spawn a new transparent frameless overlay window for extra pets!
        let url_str = format!("index.html#/overlay?instance={}", slot.instance_id);
        let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url_str.into()))
            .title(format!("VibePet — {}", slot.label))
            .inner_size(320.0, 340.0)
            .resizable(false)
            .transparent(true)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .shadow(false)
            .focused(false)
            .visible(true)
            .additional_browser_args(SHARED_WEBVIEW2_BROWSER_ARGS);

        if let Ok(win) = builder.build() {
            let _ = win.set_ignore_cursor_events(true);
            attach_pet_overlay_guards(app, &win);
            if let Some((wa, dpr)) = monitor_metrics {
                let win_w = (320.0 * dpr) as i32;
                let win_h = (340.0 * dpr) as i32;
                let step_x = (175.0 * dpr) as i32;
                let drop_offset = (100.0 * dpr) as i32;
                let x = (wa.position.x + wa.size.width as i32 - win_w - (idx as i32 * step_x))
                    .max(wa.position.x + 20);
                let y = (wa.position.y + wa.size.height as i32 - win_h - drop_offset)
                    .max(wa.position.y + 20);
                let _ = win.set_position(tauri::Position::Physical(
                    tauri::PhysicalPosition::new(x, y),
                ));
            }
            active_labels.insert(label);
        }
    }

    // Destroy any dynamic `overlay-*` windows whose slot was deleted
    for (label, win) in app.webview_windows() {
        if label.starts_with("overlay-") && !active_labels.contains(&label) {
            safety::invalidate_cached_hwnd(&label);
            if let Some(instance_id) = label.strip_prefix("overlay-") {
                if let Some(state) = app.try_state::<AppState>() {
                    finish_active_drag(app, &state, Some(instance_id));
                    if let Ok(mut regions) = state.overlay_hit_regions.write() {
                        regions.remove(instance_id);
                    }
                    if let Ok(mut bodies) = state.pet_bodies.lock() {
                        bodies.remove(instance_id);
                    }
                    if let Ok(mut paused) = state.pet_paused.write() {
                        paused.remove(instance_id);
                    }
                    let should_hide_toy = state
                        .desktop_toy
                        .lock()
                        .ok()
                        .map(|mut toy_guard| {
                            if toy_guard
                                .as_ref()
                                .is_some_and(|t| t.owner_instance_id == instance_id)
                            {
                                *toy_guard = None;
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                    if should_hide_toy {
                        hide_toy_window_and_mark_idle(app, Some(&state));
                    }
                }
            }
            let _ = win.hide();
            let _ = win.destroy();
        }
    }
}

#[tauri::command]
fn get_config(state: State<AppState>) -> AppConfig {
    state.config.read().map(|c| c.clone()).unwrap_or_default()
}

#[tauri::command]
async fn save_app_config(
    app: AppHandle,
    state: State<'_, AppState>,
    mut new_config: AppConfig,
) -> Result<AppConfig, String> {
    // Clamp numeric settings and sanitize dynamic window instance IDs
    new_config.pet_scale = new_config.pet_scale.clamp(0.5, 4.0);
    new_config.sanity.sound_volume = new_config.sanity.sound_volume.clamp(0.0, 1.0);
    new_config.sanity.break_interval_mins = new_config.sanity.break_interval_mins.clamp(5, 240);
    new_config.sanity.break_reset_idle_mins = new_config.sanity.break_reset_idle_mins.clamp(1, 60);
    new_config.ai.max_requests_per_hour = new_config.ai.max_requests_per_hour.clamp(1, 500);

    // Keep active_pets non-empty and primary synced with active_pet_id / pet_scale
    if new_config.active_pets.is_empty() {
        new_config.active_pets = models::default_active_pets();
    }
    if new_config.active_pets.len() > MAX_ACTIVE_PETS {
        new_config.active_pets.truncate(MAX_ACTIVE_PETS);
    }
    let mut seen_ids = HashSet::new();
    for (idx, slot) in new_config.active_pets.iter_mut().enumerate() {
        slot.scale = slot.scale.clamp(0.5, 4.0);
        let mut safe_id = sanitize_instance_id(&slot.instance_id, idx);
        while !seen_ids.insert(safe_id.clone()) {
            safe_id = format!("{safe_id}-{idx}");
        }
        slot.instance_id = safe_id;
    }
    if let Some(primary) = new_config
        .active_pets
        .iter()
        .find(|s| s.instance_id == "primary")
    {
        new_config.active_pet_id = primary.pet_id.clone();
        new_config.pet_scale = primary.scale;
    }

    config::save_config(&state.data_dir, &new_config)?;

    if let Ok(mut tok) = state.webhook_token.write() {
        *tok = new_config.webhook.auth_token.clone();
    }
    // Keep any already-installed ~/.vibepet helper scripts in sync with webhook port/token
    let home = integrations::home_dir_or_fallback();
    integrations::refresh_helper_scripts_if_present(
        &home,
        new_config.webhook.port,
        new_config.webhook.auth_token.as_deref(),
    );

    let autostart = app.autolaunch();
    if new_config.launch_at_login {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }

    if let Ok(mut cfg) = state.config.write() {
        *cfg = new_config.clone();
    }

    sync_pet_windows(&app, &new_config);

    // Immediately sync runtime DND state so toggling DND from pet menu/Hub/SanityTab sleeps or wakes all pets right away
    let is_fs = state.os_adapter.is_foreground_fullscreen();
    if let Ok(mut rt) = state.runtime.lock() {
        let dnd = rt.sanity.is_dnd_active(&new_config.sanity, is_fs);
        let prev_dnd = rt.status.dnd_active;
        let slots = effective_slots(&new_config);
        for slot in &slots {
            let entry = rt
                .instance_statuses
                .entry(slot.instance_id.clone())
                .or_insert_with(|| default_status_for(&slot.instance_id));
            entry.dnd_active = dnd;
            if dnd {
                entry.state = PetState::Sleep;
                entry.bubble_text = None;
            } else if prev_dnd && entry.state == PetState::Sleep {
                entry.state = PetState::Idle;
            }
            let snapshot = entry.clone();
            if slot.instance_id == "primary" {
                rt.status = snapshot.clone();
            }
            if dnd != prev_dnd {
                emit_status(&app, &snapshot);
            }
        }
    }

    let _ = app.emit("config-updated", &new_config);
    Ok(new_config)
}

#[tauri::command]
fn get_runtime_status(state: State<AppState>) -> PetRuntimeStatus {
    state
        .runtime
        .lock()
        .map(|r| r.status.clone())
        .unwrap_or_else(|_| default_status_for("primary"))
}

#[tauri::command]
fn get_instance_status(state: State<AppState>, instance_id: String) -> PetRuntimeStatus {
    state
        .runtime
        .lock()
        .map(|r| {
            r.instance_statuses
                .get(&instance_id)
                .cloned()
                .unwrap_or_else(|| default_status_for(&instance_id))
        })
        .unwrap_or_else(|_| default_status_for(&instance_id))
}

#[tauri::command]
fn list_running_apps(state: State<AppState>) -> Vec<RunningAppInfo> {
    state.os_adapter.list_running_apps()
}

#[tauri::command]
fn list_pets(state: State<AppState>) -> Vec<PetSummary> {
    petpack::list_pets(&state.data_dir)
}

#[tauri::command]
fn import_petpack_file(
    app: AppHandle,
    state: State<AppState>,
    zip_path: String,
) -> Result<PetSummary, String> {
    let summary = petpack::import_petpack(&PathBuf::from(zip_path), &state.data_dir)?;
    let _ = app.emit("pets-updated", ());
    Ok(summary)
}

#[tauri::command]
fn export_petpack_file(
    state: State<AppState>,
    pet_id: String,
    dest_zip: String,
) -> Result<String, String> {
    let safe_id = petpack::sanitize_pet_id(&pet_id)?;
    if petpack::is_builtin_pet_id(&safe_id) {
        return Err("Clone built-in mascot to a custom pet before exporting.".into());
    }
    let pet_dir = petpack::pets_root_dir(&state.data_dir).join(&safe_id);
    petpack::export_petpack(&pet_dir, &PathBuf::from(dest_zip))
}

#[tauri::command]
fn save_custom_pet(
    app: AppHandle,
    state: State<AppState>,
    manifest: PetManifest,
) -> Result<PetSummary, String> {
    let summary = petpack::save_custom_pet_manifest(&state.data_dir, manifest)?;
    let _ = app.emit("pets-updated", ());
    Ok(summary)
}

#[tauri::command]
fn upload_pet_state_asset(
    state: State<AppState>,
    pet_id: String,
    filename: String,
    data_base64: String,
) -> Result<String, String> {
    petpack::save_state_asset_file(&state.data_dir, &pet_id, &filename, &data_base64)
}

#[tauri::command]
fn read_pet_asset(
    state: State<AppState>,
    pet_id: String,
    filename: String,
) -> Result<String, String> {
    petpack::read_pet_asset_data_url(&state.data_dir, &pet_id, &filename)
}

#[tauri::command]
fn set_ai_api_key(provider: AiProvider, api_key: String) -> Result<(), String> {
    ai::keychain::set_api_key(provider, &api_key)
}

#[tauri::command]
fn has_ai_api_key(provider: AiProvider) -> bool {
    ai::keychain::has_api_key(provider)
}

#[tauri::command]
async fn test_ai_connection(state: State<'_, AppState>) -> Result<String, String> {
    let cfg = state.config.read().map(|c| c.ai.clone()).unwrap_or_default();
    let api_key = ai::keychain::get_api_key(cfg.provider);
    let msgs = vec![ChatMessage {
        role: "user".into(),
        content: "Say 'Connected!' in 3 words or fewer.".into(),
    }];
    ai::providers::send_completion(
        &cfg,
        api_key.as_deref(),
        "You are a tiny desktop pet testing connection.",
        &msgs,
    )
    .await
}

#[tauri::command]
async fn chat_with_pet(
    app: AppHandle,
    state: State<'_, AppState>,
    history: Vec<ChatMessage>,
    instance_id: Option<String>,
) -> Result<ChatResponse, String> {
    let target_instance = instance_id.unwrap_or_else(|| "primary".to_string());
    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    let pet_id = effective_slots(&cfg)
        .into_iter()
        .find(|s| s.instance_id == target_instance)
        .map(|s| s.pet_id)
        .unwrap_or_else(|| cfg.active_pet_id.clone());
    let manifest = active_manifest(&state.data_dir, &pet_id);

    let (active_app, last_event, blacklisted) = {
        let rt = state.runtime.lock().map_err(|_| "Runtime lock poisoned")?;
        (
            rt.current_window.as_ref().map(|w| w.process_name.clone()),
            rt.last_event_text.clone(),
            rt.is_blacklisted,
        )
    };

    {
        if let Ok(mut rt) = state.runtime.lock() {
            let entry = rt
                .instance_statuses
                .entry(target_instance.clone())
                .or_insert_with(|| default_status_for(&target_instance));
            entry.state = PetState::Thinking;
            entry.play_chime = false;
            let snapshot = entry.clone();
            if target_instance == "primary" {
                rt.status = snapshot.clone();
            }
            emit_status(&app, &snapshot);
        }
    }

    let mut local_guard = {
        let mut rt = state.runtime.lock().map_err(|_| "Runtime lock poisoned")?;
        std::mem::take(&mut rt.ai_guard)
    };

    let response = ai::chat_with_pet(
        &cfg.ai,
        &manifest,
        &history,
        active_app.as_deref(),
        last_event.as_deref(),
        blacklisted,
        &mut local_guard,
    )
    .await;

    if let Ok(mut rt) = state.runtime.lock() {
        rt.ai_guard = local_guard;
        let entry = rt
            .instance_statuses
            .entry(target_instance.clone())
            .or_insert_with(|| default_status_for(&target_instance));
        entry.state = PetState::Talk;
        entry.bubble_text = Some(response.reply.clone());
        entry.play_chime = false;
        let snapshot = entry.clone();
        if target_instance == "primary" {
            rt.status = snapshot.clone();
        }
        emit_status(&app, &snapshot);
    }

    Ok(response)
}

#[tauri::command]
fn get_hook_presets(state: State<AppState>) -> HookPresets {
    let cfg = state.config.read().map(|c| c.webhook.clone()).unwrap_or_default();
    webhook::generate_hook_presets(cfg.port, cfg.auth_token.as_deref())
}

#[tauri::command]
fn install_claude_hooks(state: State<AppState>) -> Result<String, String> {
    let cfg = state.config.read().map(|c| c.webhook.clone()).unwrap_or_default();
    let home = integrations::home_dir_or_fallback();
    let res = integrations::connect_integration_at(
        &home,
        "claude_code",
        cfg.port,
        cfg.auth_token.as_deref(),
    )?;
    Ok(res.config_path)
}

#[tauri::command]
fn detect_ai_integrations() -> Vec<IntegrationStatus> {
    let home = integrations::home_dir_or_fallback();
    integrations::detect_integrations(&home)
}

fn ensure_rule_for_integration(
    app: &AppHandle,
    state: &State<AppState>,
    info: &IntegrationStatus,
) {
    let Some(proc_name) = info.default_process.as_ref() else {
        return;
    };
    if let Ok(mut cfg) = state.config.write() {
        let already = cfg.rules.iter().any(|r| {
            r.match_same_target(proc_name, info.default_title_hint.as_deref())
        });
        if !already {
            cfg.rules.insert(
                0,
                BindingRule {
                    id: format!("rule-auto-{}", info.id),
                    name: info.name.clone(),
                    enabled: true,
                    is_coding_app: true,
                    r#match: RuleMatch {
                        process_name: proc_name.clone(),
                        title_contains: info.default_title_hint.clone(),
                    },
                    action: RuleAction {
                        state: info.default_state,
                        bubble_text: None,
                        sfx: None,
                    },
                    priority: 26,
                },
            );
            let _ = config::save_config(&state.data_dir, &cfg);
            let _ = app.emit("config-updated", &*cfg);
        }
    }
}

trait RuleMatchExt {
    fn match_same_target(&self, proc_name: &str, title_hint: Option<&str>) -> bool;
}

impl RuleMatchExt for BindingRule {
    fn match_same_target(&self, proc_name: &str, title_hint: Option<&str>) -> bool {
        let p_eq = self.r#match.process_name.eq_ignore_ascii_case(proc_name);
        let t_eq = match (&self.r#match.title_contains, title_hint) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            (None, None) => true,
            _ => false,
        };
        p_eq && t_eq
    }
}

#[tauri::command]
fn connect_ai_integration(
    app: AppHandle,
    state: State<AppState>,
    integration_id: String,
) -> Result<IntegrationActionResult, String> {
    let cfg = state.config.read().map(|c| c.webhook.clone()).unwrap_or_default();
    let home = integrations::home_dir_or_fallback();
    let res = integrations::connect_integration_at(
        &home,
        &integration_id,
        cfg.port,
        cfg.auth_token.as_deref(),
    )?;
    if let Some(info) = integrations::detect_integrations(&home)
        .into_iter()
        .find(|i| i.id == integration_id)
    {
        ensure_rule_for_integration(&app, &state, &info);
    }
    Ok(res)
}

#[tauri::command]
fn disconnect_ai_integration(integration_id: String) -> Result<IntegrationActionResult, String> {
    let home = integrations::home_dir_or_fallback();
    integrations::disconnect_integration_at(&home, &integration_id)
}

#[tauri::command]
fn connect_all_detected_integrations(
    app: AppHandle,
    state: State<AppState>,
) -> Result<Vec<IntegrationActionResult>, String> {
    let cfg = state.config.read().map(|c| c.webhook.clone()).unwrap_or_default();
    let home = integrations::home_dir_or_fallback();
    let detected = integrations::detect_integrations(&home);
    let mut results = Vec::new();
    for item in detected.into_iter().filter(|i| i.detected) {
        if let Ok(res) = integrations::connect_integration_at(
            &home,
            &item.id,
            cfg.port,
            cfg.auth_token.as_deref(),
        ) {
            ensure_rule_for_integration(&app, &state, &item);
            results.push(res);
        }
    }
    Ok(results)
}

#[tauri::command]
async fn capture_window_after_delay(
    state: State<'_, AppState>,
    delay_secs: u64,
) -> Result<ActiveWindowInfo, String> {
    let secs = delay_secs.clamp(1, 10);
    tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
    if let Some(win) = state.os_adapter.current_active_window() {
        return Ok(win);
    }
    Ok(ActiveWindowInfo {
        process_name: "Antigravity.exe".into(),
        window_title: "Google Antigravity IDE (Captured Preview)".into(),
        is_fullscreen: false,
    })
}

#[tauri::command]
fn get_custom_agent_command(
    state: State<AppState>,
    source_key: String,
    event: String,
    message: String,
) -> Result<String, String> {
    let cfg = state.config.read().map(|c| c.webhook.clone()).unwrap_or_default();
    let home = integrations::home_dir_or_fallback();
    integrations::ensure_helper_scripts(&home, cfg.port, cfg.auth_token.as_deref())?;
    Ok(integrations::build_custom_agent_command(
        &home,
        &source_key,
        &event,
        &message,
    ))
}

#[tauri::command]
fn trigger_test_webhook(state: State<AppState>, payload: WebhookEventPayload) -> Result<(), String> {
    state
        .webhook_tx
        .send(payload)
        .map_err(|e| format!("Failed sending test event: {e}"))
}

#[tauri::command]
fn trigger_manual_state(
    app: AppHandle,
    state: State<AppState>,
    pet_state: PetState,
    bubble_text: Option<String>,
    instance_id: Option<String>,
) -> Result<(), String> {
    let target = instance_id.unwrap_or_else(|| "primary".to_string());
    let mut rt = state.runtime.lock().map_err(|_| "Runtime lock poisoned")?;
    let entry = rt
        .instance_statuses
        .entry(target.clone())
        .or_insert_with(|| default_status_for(&target));
    entry.state = pet_state;
    entry.bubble_text = bubble_text;
    entry.play_chime = false;
    entry.chime_kind = None;
    let snapshot = entry.clone();
    if target == "primary" {
        rt.status = snapshot.clone();
    }
    emit_status(&app, &snapshot);
    Ok(())
}

#[tauri::command]
fn reset_coding_streak(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let mut rt = state.runtime.lock().map_err(|_| "Runtime lock poisoned")?;
    rt.sanity.reset_streak();
    rt.status.coding_streak_secs = 0;
    for st in rt.instance_statuses.values_mut() {
        st.coding_streak_secs = 0;
    }
    emit_status(&app, &rt.status);
    Ok(())
}

fn open_hub_internal(app: &AppHandle, check_updates: bool) {
    if let Some(hub) = app.get_webview_window("hub") {
        let _ = hub.show();
        let _ = hub.unminimize();
        let _ = hub.set_focus();
        if check_updates {
            let _ = app.emit_to("hub", "trigger-update-check", ());
        }
        return;
    }

    let url = if check_updates {
        "index.html#/hub?checkUpdates=1"
    } else {
        "index.html#/hub"
    };
    let builder = WebviewWindowBuilder::new(app, "hub", WebviewUrl::App(url.into()))
        .title("VibePet — Control Hub")
        .inner_size(1060.0, 720.0)
        .min_inner_size(840.0, 580.0)
        .resizable(true)
        .center()
        .visible(true)
        .additional_browser_args(SHARED_WEBVIEW2_BROWSER_ARGS);

    if let Ok(hub) = builder.build() {
        hub.on_window_event(|ev| {
            if let WindowEvent::Destroyed = ev {
                safety::invalidate_cached_hwnd("hub");
            }
        });
        let _ = hub.set_focus();
    }
}

fn build_and_open_hub_window(app: &AppHandle) {
    open_hub_internal(app, false);
}

#[tauri::command]
fn open_hub_window(app: AppHandle) {
    open_hub_internal(&app, false);
}

#[tauri::command]
fn set_overlay_hit_rects(
    state: State<AppState>,
    instance_id: String,
    rects: Vec<OverlayHitRect>,
    force_interactive: Option<bool>,
) {
    let sanitized: Vec<OverlayHitRect> = rects
        .into_iter()
        .filter(|r| {
            r.x.is_finite()
                && r.y.is_finite()
                && r.width.is_finite()
                && r.height.is_finite()
                && r.width > 0.0
                && r.height > 0.0
        })
        .take(8)
        .collect();
    if let Ok(mut map) = state.overlay_hit_regions.write() {
        let entry = map.entry(instance_id).or_default();
        entry.rects = sanitized;
        if let Some(force) = force_interactive {
            entry.force_interactive = force;
        }
    }
}

fn emit_pet_motion_state(app: &AppHandle, ev: &PetMotionStateEvent) {
    let label = window_label_for_slot(&ev.instance_id);
    let _ = app.emit_to(&label, "pet-motion-state", ev);
}

#[tauri::command]
fn set_pet_motion_paused(state: State<AppState>, instance_id: String, paused: bool) {
    if let Ok(mut map) = state.pet_paused.write() {
        map.insert(instance_id, paused);
    }
}

fn attach_pet_overlay_guards(app: &AppHandle, win: &tauri::WebviewWindow) {
    let label = win.label().to_string();
    let app_handle = app.clone();
    win.on_window_event(move |ev| match ev {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if label == "toy" {
                if let Some(state) = app_handle.try_state::<AppState>() {
                    hide_toy_window_and_mark_idle(&app_handle, Some(&state));
                    if let Ok(mut guard) = state.desktop_toy.lock() {
                        if let Some(toy) = guard.take() {
                            let ev = toy.to_event(false);
                            emit_toy_state(&app_handle, &ev);
                        }
                    }
                } else {
                    hide_toy_window_and_mark_idle(&app_handle, None);
                }
            }
        }
        WindowEvent::Destroyed => {
            safety::invalidate_cached_hwnd(&label);
            if label == "toy" {
                if let Some(state) = app_handle.try_state::<AppState>() {
                    if let Ok(mut guard) = state.toy_hidden_since.lock() {
                        *guard = None;
                    }
                }
            }
        }
        _ => {}
    });
}

fn nonblocking_cursor_pos(
    os: &dyn OsPlatformAdapter,
    win: &tauri::WebviewWindow,
) -> Option<(f64, f64)> {
    if let Some(pos) = os.cursor_screen_pos() {
        return Some(pos);
    }
    win.cursor_position().ok().map(|p| (p.x, p.y))
}

#[cfg(target_os = "windows")]
fn cached_hwnd_for_window(os: &dyn OsPlatformAdapter, win: &tauri::WebviewWindow) -> Option<isize> {
    let label = win.label();
    if let Some(hwnd) = safety::get_cached_hwnd(label) {
        if os.is_window_valid(hwnd) {
            return Some(hwnd);
        }
        safety::invalidate_cached_hwnd(label);
    }
    if let Ok(raw) = win.hwnd() {
        let hwnd = raw.0 as isize;
        if hwnd != 0 {
            safety::set_cached_hwnd(label, hwnd);
            return Some(hwnd);
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
fn cached_hwnd_for_window(_os: &dyn OsPlatformAdapter, _win: &tauri::WebviewWindow) -> Option<isize> {
    None
}

fn nonblocking_window_rect(
    os: &dyn OsPlatformAdapter,
    win: &tauri::WebviewWindow,
) -> Option<(i32, i32, i32, i32)> {
    if let Some(hwnd) = cached_hwnd_for_window(os, win) {
        if let Some(rect) = os.window_screen_rect(hwnd) {
            return Some(rect);
        }
        if !os.is_window_valid(hwnd) {
            safety::invalidate_cached_hwnd(win.label());
        }
        return None;
    }
    if !win.is_visible().unwrap_or(false) {
        return None;
    }
    let pos = win.inner_position().or_else(|_| win.outer_position()).ok()?;
    let size = win.outer_size().ok()?;
    Some((pos.x, pos.y, size.width as i32, size.height as i32))
}

fn nonblocking_window_pos(
    os: &dyn OsPlatformAdapter,
    win: &tauri::WebviewWindow,
) -> Option<(i32, i32)> {
    nonblocking_window_rect(os, win).map(|(x, y, _, _)| (x, y))
}

fn emit_toy_state(app: &AppHandle, ev: &DesktopToyEvent) {
    let owner_label = window_label_for_slot(&ev.owner_instance_id);
    let _ = app.emit_to("toy", "toy-state", ev);
    let _ = app.emit_to(&owner_label, "toy-state", ev);
}

fn live_sprite_rect(state: &AppState, instance_id: &str) -> OverlayHitRect {
    state
        .overlay_hit_regions
        .read()
        .ok()
        .and_then(|map| map.get(instance_id).and_then(|r| r.rects.first().copied()))
        .unwrap_or_else(models::default_sprite_hit_rect)
}

fn finish_active_drag(app: &AppHandle, state: &AppState, filter_instance: Option<&str>) {
    let finished = if let Ok(mut guard) = state.active_drag.lock() {
        match guard.as_ref() {
            Some(d) if filter_instance.is_none_or(|id| d.instance_id == id) => guard.take(),
            _ => None,
        }
    } else {
        None
    };

    let Some(drag) = finished else {
        return;
    };

    if let Ok(mut map) = state.overlay_hit_regions.write() {
        if let Some(entry) = map.get_mut(&drag.instance_id) {
            entry.force_interactive = false;
            entry.outside_ticks = 0;
        }
    }

    // Read actual OS window position on release without risking a tao main-thread panic
    let win_opt = app.get_webview_window(&drag.label);
    let win_rect = win_opt
        .as_ref()
        .and_then(|w| nonblocking_window_rect(&*state.os_adapter, w));
    let (final_x, final_y, win_w, win_h) = win_rect
        .map(|(x, y, w, h)| (x as f64, y as f64, w as f64, h as f64))
        .unwrap_or((drag.last_x, drag.last_y, 320.0 * drag.dpr, 340.0 * drag.dpr));

    // If the user held the pet still before dropping, release with zero throw momentum
    let stale_vel = drag.last_moved_at.elapsed() > Duration::from_millis(85);
    let (vx, vy) = if !drag.moved || stale_vel {
        (0.0, 0.0)
    } else {
        models::clamp_drag_release_velocity(drag.vx, drag.vy, drag.dpr)
    };

    // Immediately hand released position & toss velocity to Rust's native 60Hz gravity loop
    // using a freshly queried monitor work area at the drop point (fixes multi-monitor drops).
    let sprite_rect = live_sprite_rect(state, &drag.instance_id);
    let floor_y = win_opt
        .as_ref()
        .and_then(|w| {
            monitor_work_area_for_point(w, final_x + win_w * 0.5, final_y + win_h * 0.5, true)
        })
        .map(|wa| physics::compute_pet_bounds(wa, win_w, sprite_rect).floor_y)
        .unwrap_or(final_y);
    let stayed_grounded = !drag.moved && final_y >= floor_y - 4.0;
    let now = Instant::now();
    if let Ok(mut bodies) = state.pet_bodies.lock() {
        let entry = bodies
            .entry(drag.instance_id.clone())
            .or_insert_with(|| PetBodyRuntime {
                body: physics::PetPhysicsBody::new(final_x, final_y, stayed_grounded, now.elapsed().as_nanos() as u64 ^ 0x517c_c1b7_2722_0a95),
                last_tick_at: now,
                last_walking: false,
                last_facing_left: false,
                last_falling: false,
                last_chasing: false,
                last_eating: false,
            });
        entry.body.x = final_x;
        entry.body.y = final_y;
        entry.body.vx = vx;
        entry.body.vy = vy;
        entry.body.grounded = stayed_grounded;
        entry.body.mode = physics::PetMotionMode::Rest;
        entry.body.mode_timer_secs = 2.2;
        entry.last_tick_at = now;
    }

    let _ = app.emit_to(
        &drag.label,
        "overlay-drag-motion",
        OverlayDragMotionEvent {
            instance_id: drag.instance_id.clone(),
            dragging: false,
            tilt_deg: 0.0,
            lifted_high: false,
        },
    );

    let _ = app.emit_to(
        &drag.label,
        "overlay-drag-ended",
        OverlayDragEndedEvent {
            instance_id: drag.instance_id,
            x: final_x,
            y: final_y,
            vx,
            vy,
            moved: drag.moved,
        },
    );
}

fn monitor_work_area_for_point(
    win: &tauri::WebviewWindow,
    px: f64,
    py: f64,
    force_refresh: bool,
) -> Option<safety::CachedWorkArea> {
    if !force_refresh {
        if let Some(cached) = safety::get_cached_monitors_if_fresh() {
            return safety::pick_work_area_for_point(&cached, px, py);
        }
    }

    let mut list: Vec<safety::CachedWorkArea> = Vec::new();
    if let Ok(monitors) = win.available_monitors() {
        for m in monitors {
            let wa = *m.work_area();
            let dpr = if m.scale_factor().is_finite() {
                m.scale_factor().max(0.5)
            } else {
                1.0
            };
            list.push(safety::CachedWorkArea {
                x: wa.position.x as f64,
                y: wa.position.y as f64,
                width: wa.size.width as f64,
                height: wa.size.height as f64,
                dpr,
            });
        }
    }

    if list.is_empty() {
        if let Ok(Some(m)) = win.current_monitor() {
            let wa = *m.work_area();
            let dpr = if m.scale_factor().is_finite() {
                m.scale_factor().max(0.5)
            } else {
                1.0
            };
            list.push(safety::CachedWorkArea {
                x: wa.position.x as f64,
                y: wa.position.y as f64,
                width: wa.size.width as f64,
                height: wa.size.height as f64,
                dpr,
            });
        }
    }

    safety::update_cached_monitors(list.clone());
    safety::pick_work_area_for_point(&list, px, py)
}

#[tauri::command]
fn begin_overlay_drag(
    app: AppHandle,
    state: State<AppState>,
    instance_id: String,
) -> Result<(), String> {
    let label = window_label_for_slot(&instance_id);
    let win = app
        .get_webview_window(&label)
        .ok_or_else(|| format!("Overlay window '{label}' not found"))?;
    let (pos_x, pos_y) = nonblocking_window_pos(&*state.os_adapter, &win)
        .ok_or_else(|| "Overlay window is not currently visible".to_string())?;

    // Fast click guard: if the primary mouse button is already released by the time IPC arrives,
    // immediately report a non-moved tap so the pet never gets stuck in drag mode.
    if state.os_adapter.is_primary_mouse_button_down() == Some(false) {
        let _ = app.emit_to(
            &label,
            "overlay-drag-ended",
            OverlayDragEndedEvent {
                instance_id,
                x: pos_x as f64,
                y: pos_y as f64,
                vx: 0.0,
                vy: 0.0,
                moved: false,
            },
        );
        return Ok(());
    }

    let (cursor_x, cursor_y) = nonblocking_cursor_pos(&*state.os_adapter, &win)
        .ok_or_else(|| "Failed reading cursor position".to_string())?;
    let dpr = monitor_work_area_for_point(&win, cursor_x, cursor_y, true)
        .map(|m| m.dpr)
        .unwrap_or(1.0)
        .max(0.5);

    let sprite_rect = state
        .overlay_hit_regions
        .read()
        .ok()
        .and_then(|map| map.get(&instance_id).and_then(|r| r.rects.first().copied()))
        .unwrap_or_else(models::default_sprite_hit_rect);

    if let Ok(mut map) = state.overlay_hit_regions.write() {
        let entry = map.entry(instance_id.clone()).or_default();
        entry.force_interactive = true;
        entry.last_ignore = Some(false);
        entry.outside_ticks = 0;
    }
    let _ = win.set_ignore_cursor_events(false);

    let now = Instant::now();
    if let Ok(mut guard) = state.active_drag.lock() {
        *guard = Some(ActiveOverlayDrag {
            instance_id,
            label,
            offset_x: cursor_x - pos_x as f64,
            offset_y: cursor_y - pos_y as f64,
            start_cursor_x: cursor_x,
            start_cursor_y: cursor_y,
            last_x: pos_x as f64,
            last_y: pos_y as f64,
            vx: 0.0,
            vy: 0.0,
            moved: false,
            last_sample_at: now,
            last_moved_at: now,
            dpr,
            sprite_left_logical: sprite_rect.x,
            sprite_right_logical: sprite_rect.x + sprite_rect.width,
            sprite_top_logical: sprite_rect.y,
            sprite_bottom_logical: sprite_rect.y + sprite_rect.height,
            motion_tick: 0,
        });
    }
    Ok(())
}

#[tauri::command]
fn end_overlay_drag(app: AppHandle, state: State<AppState>, instance_id: String) {
    finish_active_drag(&app, &state, Some(&instance_id));
}

fn emit_pet_reaction(
    app: &AppHandle,
    state: &AppState,
    instance_id: &str,
    pet_state: PetState,
    bubble: String,
    chime_kind: Option<&str>,
    hold_ms: u64,
) {
    let sound_enabled = state
        .config
        .read()
        .map(|c| c.sanity.sound_enabled)
        .unwrap_or(true);
    if let Ok(mut rt) = state.runtime.lock() {
        let entry = rt
            .instance_statuses
            .entry(instance_id.to_string())
            .or_insert_with(|| default_status_for(instance_id));
        let quiet = entry.dnd_active;
        entry.state = pet_state;
        entry.bubble_text = Some(bubble);
        entry.play_chime = !quiet && sound_enabled && chime_kind.is_some();
        entry.chime_kind = if !quiet {
            chime_kind.map(|s| s.to_string())
        } else {
            None
        };
        let snapshot = entry.clone();
        if instance_id == "primary" {
            rt.status = snapshot.clone();
        }
        rt.reaction_until.insert(
            instance_id.to_string(),
            Instant::now() + Duration::from_millis(hold_ms),
        );
        emit_status(app, &snapshot);
    }
}

fn emit_celebrate_status(
    app: &AppHandle,
    state: &AppState,
    instance_id: &str,
    bubble: String,
    chime_kind: Option<&str>,
) {
    emit_pet_reaction(
        app,
        state,
        instance_id,
        PetState::Celebrate,
        bubble,
        chime_kind,
        4200,
    );
}

#[tauri::command]
fn feed_pet(
    app: AppHandle,
    state: State<AppState>,
    instance_id: String,
    snack: SnackKind,
) -> Result<PetCareState, String> {
    let now = models::now_unix_secs();
    let (care_snapshot, reaction, updated_cfg) = {
        let mut cfg = state
            .config
            .write()
            .map_err(|_| "Config lock poisoned".to_string())?;
        let care = cfg.pet_care.entry(instance_id.clone()).or_default();
        let reaction = care.feed(snack, now);
        let snap = care.clone();
        config::save_config(&state.data_dir, &cfg)?;
        (snap, reaction, cfg.clone())
    };
    let _ = app.emit("config-updated", &updated_cfg);
    emit_celebrate_status(&app, &state, &instance_id, reaction.to_string(), Some("done"));
    Ok(care_snapshot)
}

#[tauri::command]
fn pat_pet(
    app: AppHandle,
    state: State<AppState>,
    instance_id: String,
) -> Result<PetCareState, String> {
    let now = models::now_unix_secs();
    let (care_snapshot, updated_cfg) = {
        let mut cfg = state
            .config
            .write()
            .map_err(|_| "Config lock poisoned".to_string())?;
        let care = cfg.pet_care.entry(instance_id.clone()).or_default();
        care.pat(now);
        let snap = care.clone();
        config::save_config(&state.data_dir, &cfg)?;
        (snap, cfg.clone())
    };
    let _ = app.emit("config-updated", &updated_cfg);
    let quips = [
        "Purr... keep shipping, you got this!",
        "Hehe, good vibes! One commit at a time!",
        "Headpats received! +100% coding sanity!",
    ];
    let pick = quips[(now as usize) % quips.len()];
    emit_celebrate_status(&app, &state, &instance_id, pick.to_string(), None);
    Ok(care_snapshot)
}

#[tauri::command]
fn get_desktop_toy_state(state: State<AppState>) -> Option<DesktopToyEvent> {
    state
        .desktop_toy
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|t| t.to_event(true)))
}

fn ensure_toy_window(app: &AppHandle) -> Result<tauri::WebviewWindow, String> {
    if let Some(existing) = app.get_webview_window("toy") {
        return Ok(existing);
    }
    let win = WebviewWindowBuilder::new(app, "toy", WebviewUrl::App("index.html#/toy".into()))
        .title("VibePet Toy")
        .inner_size(TOY_WINDOW_LOGICAL_SIZE, TOY_WINDOW_LOGICAL_SIZE)
        .resizable(false)
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .focused(false)
        .visible(false)
        .additional_browser_args(SHARED_WEBVIEW2_BROWSER_ARGS)
        .build()
        .map_err(|e| format!("Failed creating desktop toy window: {e}"))?;
    attach_pet_overlay_guards(app, &win);
    Ok(win)
}

fn pseudo_jitter() -> (f64, f64) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(42);
    let jx = ((nanos % 100) as f64) / 100.0;
    let jy = (((nanos / 100) % 100) as f64) / 100.0;
    (jx, jy)
}

fn spawn_desktop_prop(
    app: &AppHandle,
    state: &AppState,
    instance_id: String,
    mode: DesktopPropMode,
    toy_kind: ToyKind,
    snack_kind: Option<SnackKind>,
) -> Result<DesktopToyEvent, String> {
    let pet_label = window_label_for_slot(&instance_id);
    let pet_win = app
        .get_webview_window(&pet_label)
        .ok_or_else(|| format!("Pet window '{pet_label}' not found"))?;
    let (pet_x, pet_y, pet_w, pet_h) = nonblocking_window_rect(&*state.os_adapter, &pet_win)
        .ok_or_else(|| "Pet overlay window is currently hidden or unavailable".to_string())?;

    let pet_center_x = pet_x as f64 + pet_w as f64 * 0.5;
    let pet_center_y = pet_y as f64 + pet_h as f64 * 0.72;
    let wa = monitor_work_area_for_point(&pet_win, pet_center_x, pet_center_y, true)
        .ok_or_else(|| "Unable to determine active monitor".to_string())?;
    let dpr = wa.dpr.max(0.5);

    let toy_half = (TOY_WINDOW_LOGICAL_SIZE * 0.5) * dpr;
    let raw_min_x = wa.x + toy_half + 10.0 * dpr;
    let raw_max_x = wa.x + wa.width - toy_half - 10.0 * dpr;
    let raw_min_y = wa.y + toy_half;
    let raw_floor_y = wa.y + wa.height - toy_half + 12.0 * dpr;

    let (min_x, max_x) = safety::safe_bounds_pair(raw_min_x, raw_max_x, raw_min_x);
    let (min_y, floor_y) = safety::safe_bounds_pair(raw_min_y, raw_floor_y, raw_floor_y);

    let mid_x = wa.x + wa.width * 0.5;
    let dir = if pet_center_x >= mid_x { -1.0 } else { 1.0 };
    let (jitter_x, jitter_y) = pseudo_jitter();

    let (vx, vy, start_offset_x, start_offset_y) = match mode {
        DesktopPropMode::Toy => (
            dir * (580.0 + jitter_x * 260.0) * dpr,
            -(700.0 + jitter_y * 180.0) * dpr,
            dir * 28.0 * dpr,
            46.0 * dpr,
        ),
        DesktopPropMode::Food => (
            dir * (225.0 + jitter_x * 80.0) * dpr,
            -(430.0 + jitter_y * 70.0) * dpr,
            dir * 24.0 * dpr,
            48.0 * dpr,
        ),
    };

    let start_x = safety::safe_clamp(pet_center_x + start_offset_x, min_x, max_x);
    let start_y = safety::safe_clamp(pet_center_y - start_offset_y, min_y, floor_y);

    // Lazily spawn (or reuse cached) transparent "toy" window with single-renderer profile
    if let Ok(mut hidden_guard) = state.toy_hidden_since.lock() {
        *hidden_guard = None;
    }
    let toy_win = ensure_toy_window(app)?;
    let _ = toy_win.set_ignore_cursor_events(true);
    let _ = toy_win.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(
        (start_x - toy_half).round() as i32,
        (start_y - toy_half).round() as i32,
    )));
    let _ = toy_win.show();

    let now = Instant::now();
    let toy = ActiveDesktopToy {
        owner_instance_id: instance_id,
        mode,
        toy_kind,
        snack_kind,
        phase: ToyPhase::Flying,
        x: start_x,
        y: start_y,
        vx,
        vy,
        rotation: 0.0,
        bounces: 0,
        home_x: pet_x as f64,
        min_x,
        max_x,
        min_y,
        floor_y,
        dpr,
        spawned_at: now,
        last_tick_at: now,
        ready_until: None,
        return_started_at: None,
        eating_until: None,
        grab_start_x: start_x,
        grab_start_y: start_y,
        grab_moved: false,
        toy_last_ignore: Some(true),
        emit_counter: 0,
    };
    let ev = toy.to_event(true);

    let prev_owner_cancel = if let Ok(mut guard) = state.desktop_toy.lock() {
        let prev = guard
            .as_ref()
            .filter(|old| old.owner_instance_id != toy.owner_instance_id)
            .map(|old| old.to_event(false));
        *guard = Some(toy);
        prev
    } else {
        None
    };

    if let Some(cancel_ev) = prev_owner_cancel {
        emit_toy_state(app, &cancel_ev);
    }
    emit_toy_state(app, &ev);
    Ok(ev)
}

#[tauri::command]
async fn throw_desktop_toy(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    toy_kind: ToyKind,
) -> Result<DesktopToyEvent, String> {
    let ev = spawn_desktop_prop(
        &app,
        &state,
        instance_id.clone(),
        DesktopPropMode::Toy,
        toy_kind,
        None,
    )?;
    emit_pet_reaction(
        &app,
        &state,
        &instance_id,
        PetState::Walk,
        "Ooh! I'll get it!".to_string(),
        None,
        2200,
    );
    Ok(ev)
}

#[tauri::command]
async fn drop_pet_food(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    snack: SnackKind,
) -> Result<DesktopToyEvent, String> {
    let ev = spawn_desktop_prop(
        &app,
        &state,
        instance_id.clone(),
        DesktopPropMode::Food,
        ToyKind::Yarn,
        Some(snack),
    )?;
    let smell = match snack {
        SnackKind::Fish => "Ooh! Fresh tuna! Coming!",
        SnackKind::Ramen => "Smells like hot ramen!",
        SnackKind::Donut => "Ooh! Glazed donut!",
        SnackKind::Matcha => "Iced matcha time!",
    };
    emit_pet_reaction(
        &app,
        &state,
        &instance_id,
        PetState::Walk,
        smell.to_string(),
        None,
        2500,
    );
    Ok(ev)
}

#[tauri::command]
fn catch_desktop_toy(app: AppHandle, state: State<AppState>, instance_id: String) {
    let ev = if let Ok(mut guard) = state.desktop_toy.lock() {
        if let Some(toy) = guard.as_mut() {
            let elapsed_ms = toy.spawned_at.elapsed().as_millis() as u64;
            let allowed = models::compute_prop_can_catch(
                toy.mode,
                toy.phase,
                elapsed_ms,
                toy.bounces,
            );
            if toy.owner_instance_id == instance_id
                && toy.mode == DesktopPropMode::Toy
                && allowed
            {
                toy.phase = ToyPhase::Carried;
                toy.vx = 0.0;
                toy.vy = 0.0;
                toy.return_started_at = Some(Instant::now());
                Some(toy.to_event(true))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    if let Some(payload) = ev {
        emit_toy_state(&app, &payload);
    }
}

#[tauri::command]
fn start_eating_food(app: AppHandle, state: State<AppState>, instance_id: String) {
    let ev = if let Ok(mut guard) = state.desktop_toy.lock() {
        if let Some(toy) = guard.as_mut() {
            if toy.owner_instance_id == instance_id
                && toy.mode == DesktopPropMode::Food
                && matches!(toy.phase, ToyPhase::Flying | ToyPhase::Settled)
            {
                toy.phase = ToyPhase::Eating;
                toy.vx = 0.0;
                toy.vy = 0.0;
                toy.eating_until = Some(Instant::now() + Duration::from_millis(780));
                Some(toy.to_event(true))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    if let Some(payload) = ev {
        emit_toy_state(&app, &payload);
    }
}

fn finalize_food_eat(
    app: &AppHandle,
    state: &AppState,
    instance_id: &str,
) -> Result<PetCareState, String> {
    let taken = state
        .desktop_toy
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    hide_toy_window_and_mark_idle(app, Some(state));
    let snack = taken
        .as_ref()
        .and_then(|t| t.snack_kind)
        .unwrap_or(SnackKind::Fish);
    if let Some(t) = taken {
        emit_toy_state(app, &t.to_event(false));
    }

    let now = models::now_unix_secs();
    let (care_snapshot, reaction, updated_cfg) = {
        let mut cfg = state
            .config
            .write()
            .map_err(|_| "Config lock poisoned".to_string())?;
        let care = cfg.pet_care.entry(instance_id.to_string()).or_default();
        let reaction = care.feed(snack, now);
        let snap = care.clone();
        config::save_config(&state.data_dir, &cfg)?;
        (snap, reaction, cfg.clone())
    };
    let _ = app.emit("config-updated", &updated_cfg);
    emit_celebrate_status(app, state, instance_id, reaction.to_string(), Some("done"));
    Ok(care_snapshot)
}

#[tauri::command]
fn complete_food_eat(
    app: AppHandle,
    state: State<AppState>,
    instance_id: String,
) -> Result<PetCareState, String> {
    finalize_food_eat(&app, &state, &instance_id)
}

fn finalize_toy_fetch_to_ready(
    app: &AppHandle,
    state: &AppState,
    instance_id: &str,
) -> Result<PetCareState, String> {
    // Drop the toy right beside the pet in interactive `Ready` mode for 7 seconds so the user
    // can immediately click-throw or grab-and-fling it again without reopening any menu!
    let sprite_rect = live_sprite_rect(state, instance_id);
    let ready_event = if let Ok(mut guard) = state.desktop_toy.lock() {
        if let Some(toy) = guard.as_mut() {
            let pet_label = window_label_for_slot(instance_id);
            if let Some(pet_win) = app.get_webview_window(&pet_label) {
                if let Some((px, _)) = nonblocking_window_pos(&*state.os_adapter, &pet_win) {
                    let sprite_center =
                        px as f64 + (sprite_rect.x + sprite_rect.width * 0.5) * toy.dpr;
                    let drop_offset = (sprite_rect.width * 0.5 + 34.0) * toy.dpr;
                    let drop_side = if sprite_center > (toy.min_x + toy.max_x) * 0.5 {
                        -drop_offset
                    } else {
                        drop_offset
                    };
                    toy.x = safety::safe_clamp(sprite_center + drop_side, toy.min_x, toy.max_x);
                    toy.y = toy.floor_y;
                    toy.home_x = px as f64;
                }
            }
            toy.phase = ToyPhase::Ready;
            toy.vx = 0.0;
            toy.vy = 0.0;
            toy.bounces = 0;
            toy.return_started_at = None;
            toy.eating_until = None;
            toy.ready_until = Some(Instant::now() + Duration::from_secs(7));
            let toy_half = (TOY_WINDOW_LOGICAL_SIZE * 0.5) * toy.dpr;
            if let Some(toy_win) = app.get_webview_window("toy") {
                let _ = toy_win.set_position(tauri::Position::Physical(
                    tauri::PhysicalPosition::new(
                        (toy.x - toy_half).round() as i32,
                        (toy.y - toy_half).round() as i32,
                    ),
                ));
            }
            Some(toy.to_event(true))
        } else {
            None
        }
    } else {
        None
    };

    if let Some(ev) = ready_event {
        emit_toy_state(app, &ev);
    }

    let now = models::now_unix_secs();
    let (care_snapshot, updated_cfg) = {
        let mut cfg = state
            .config
            .write()
            .map_err(|_| "Config lock poisoned".to_string())?;
        let care = cfg.pet_care.entry(instance_id.to_string()).or_default();
        care.complete_fetch(now);
        let snap = care.clone();
        config::save_config(&state.data_dir, &cfg)?;
        (snap, cfg.clone())
    };
    let _ = app.emit("config-updated", &updated_cfg);
    emit_celebrate_status(
        app,
        state,
        instance_id,
        "Caught it! Grab & fling it again!".to_string(),
        Some("done"),
    );
    Ok(care_snapshot)
}

#[tauri::command]
fn complete_toy_fetch(
    app: AppHandle,
    state: State<AppState>,
    instance_id: String,
) -> Result<PetCareState, String> {
    finalize_toy_fetch_to_ready(&app, &state, &instance_id)
}

fn finish_toy_grab(app: &AppHandle, state: &AppState) {
    let launched = if let Ok(mut guard) = state.desktop_toy.lock() {
        if let Some(toy) = guard.as_mut() {
            if toy.phase != ToyPhase::Grabbed {
                None
            } else {
                let pet_label = window_label_for_slot(&toy.owner_instance_id);
                if let Some(pet_win) = app.get_webview_window(&pet_label) {
                    if let Some((px, _)) = nonblocking_window_pos(&*state.os_adapter, &pet_win) {
                        toy.home_x = px as f64;
                    }
                }
                let dpr = if toy.dpr.is_finite() {
                    toy.dpr.max(0.5)
                } else {
                    1.0
                };
                toy.dpr = dpr;
                let speed = toy.vx.hypot(toy.vy);
                if toy.grab_moved && speed > 150.0 * dpr {
                    // Launch with the user's real fling momentum (preserves downward bounces!)
                    let (vx, vy) = physics::compute_toy_release_velocity(toy.vx, toy.vy, dpr);
                    toy.vx = vx;
                    toy.vy = vy;
                } else {
                    // Simple click on the ready toy -> lively automatic throw across the desktop!
                    let mid_x = (toy.min_x + toy.max_x) * 0.5;
                    let dir = if toy.x >= mid_x { -1.0 } else { 1.0 };
                    let (jx, jy) = pseudo_jitter();
                    toy.vx = dir * (600.0 + jx * 240.0) * dpr;
                    toy.vy = -(720.0 + jy * 160.0) * dpr;
                }
                toy.phase = ToyPhase::Flying;
                toy.bounces = 0;
                toy.spawned_at = Instant::now();
                toy.last_tick_at = Instant::now();
                toy.ready_until = None;
                toy.return_started_at = None;
                toy.eating_until = None;
                toy.grab_moved = false;
                toy.toy_last_ignore = Some(true);
                if let Some(toy_win) = app.get_webview_window("toy") {
                    let _ = toy_win.set_ignore_cursor_events(true);
                }
                Some((toy.owner_instance_id.clone(), toy.to_event(true)))
            }
        } else {
            None
        }
    } else {
        None
    };

    if let Some((owner_id, ev)) = launched {
        emit_toy_state(app, &ev);
        emit_pet_reaction(
            app,
            state,
            &owner_id,
            PetState::Walk,
            "Wheee! On my way!".to_string(),
            None,
            1800,
        );
    }
}

#[tauri::command]
fn grab_desktop_toy(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let Some(toy_win) = app.get_webview_window("toy") else {
        return Ok(());
    };
    let (cursor_x, cursor_y) = nonblocking_cursor_pos(&*state.os_adapter, &toy_win)
        .ok_or_else(|| "Failed reading toy cursor".to_string())?;

    let fast_click_launch = {
        let mut guard = state
            .desktop_toy
            .lock()
            .map_err(|_| "Toy lock poisoned".to_string())?;
        if let Some(toy) = guard.as_mut() {
            if toy.mode != DesktopPropMode::Toy
                || !matches!(toy.phase, ToyPhase::Ready | ToyPhase::Settled)
            {
                return Ok(());
            }
            toy.phase = ToyPhase::Grabbed;
            toy.vx = 0.0;
            toy.vy = 0.0;
            toy.ready_until = None;
            toy.grab_start_x = cursor_x;
            toy.grab_start_y = cursor_y;
            toy.grab_moved = false;
            toy.last_tick_at = Instant::now();
            toy.toy_last_ignore = Some(false);
            let _ = toy_win.set_ignore_cursor_events(false);
            emit_toy_state(&app, &toy.to_event(true));
            state.os_adapter.is_primary_mouse_button_down() == Some(false)
        } else {
            false
        }
    };

    if fast_click_launch {
        finish_toy_grab(&app, &state);
    }
    Ok(())
}

#[tauri::command]
fn release_desktop_toy(app: AppHandle, state: State<AppState>) {
    finish_toy_grab(&app, &state);
}

#[tauri::command]
fn get_app_version() -> String {
    updater::CURRENT_VERSION.to_string()
}

#[tauri::command]
fn get_cached_update_info(state: State<AppState>) -> Option<updater::UpdateInfo> {
    state.latest_update.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
async fn check_for_updates(state: State<'_, AppState>) -> Result<updater::UpdateInfo, String> {
    let info = updater::check_latest_release().await?;
    if let Ok(mut guard) = state.latest_update.lock() {
        *guard = if info.update_available {
            Some(info.clone())
        } else {
            None
        };
    }
    Ok(info)
}

#[tauri::command]
async fn install_app_update(app: AppHandle) -> Result<String, String> {
    updater::download_and_launch_update(&app).await
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_hub = MenuItem::with_id(app, "show_hub", "Open Control Hub", true, None::<&str>)?;
    let toggle_pet = MenuItem::with_id(app, "toggle_pet", "Toggle All Pets", true, None::<&str>)?;
    let toggle_dnd = MenuItem::with_id(app, "toggle_dnd", "Toggle Do Not Disturb", true, None::<&str>)?;
    let check_updates = MenuItem::with_id(app, "check_updates", "Check for Updates", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit VibePet", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&show_hub, &toggle_pet, &toggle_dnd, &check_updates, &quit],
    )?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("VibePet — Vibecoder Squad Companion")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show_hub" => open_hub_window(app.clone()),
            "check_updates" => {
                open_hub_internal(app, true);
            }
            "toggle_pet" => {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(mut cfg) = state.config.write() {
                        cfg.overlay_visible = !cfg.overlay_visible;
                        let _ = config::save_config(&state.data_dir, &cfg);
                        let updated = cfg.clone();
                        drop(cfg);
                        let app_clone = app.clone();
                        let updated_clone = updated.clone();
                        tauri::async_runtime::spawn(async move {
                            sync_pet_windows(&app_clone, &updated_clone);
                        });
                        let _ = app.emit("config-updated", &updated);
                    }
                }
            }
            "toggle_dnd" => {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(mut cfg) = state.config.write() {
                        cfg.sanity.dnd_manual = !cfg.sanity.dnd_manual;
                        let _ = config::save_config(&state.data_dir, &cfg);
                        let updated = cfg.clone();
                        drop(cfg);
                        if let Ok(mut rt) = state.runtime.lock() {
                            rt.status.dnd_active = updated.sanity.dnd_manual;
                            for st in rt.instance_statuses.values_mut() {
                                st.dnd_active = updated.sanity.dnd_manual;
                            }
                            for st in rt.instance_statuses.values() {
                                emit_status(app, st);
                            }
                        }
                        let _ = app.emit("config-updated", &updated);
                    }
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_hub_window(tray.app_handle().clone());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

fn spawn_background_loops(
    app: AppHandle,
    mut win_rx: mpsc::UnboundedReceiver<ActiveWindowInfo>,
    mut hook_rx: mpsc::UnboundedReceiver<WebhookEventPayload>,
) {
    // 1. Active Window Event Loop (routes to matching multi-pet slots)
    let app_win = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(info) = win_rx.recv().await {
            let Some(state) = app_win.try_state::<AppState>() else {
                continue;
            };
            let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
            let eval = rules::evaluate_active_window(&info, &cfg.rules, &cfg.blacklist);
            let slots = effective_slots(&cfg);

            if let Ok(mut rt) = state.runtime.lock() {
                let dnd = rt.sanity.is_dnd_active(&cfg.sanity, info.is_fullscreen);
                let streak = rt.sanity.coding_streak_secs;
                rt.current_window = Some(info.clone());
                rt.is_coding_app = eval.is_coding_app;
                rt.is_blacklisted = eval.blacklisted;

                let active_app = if eval.blacklisted {
                    None
                } else {
                    Some(info.process_name.clone())
                };

                for slot in &slots {
                    if !slot.enabled {
                        continue;
                    }
                    let matched_slot = rules::slot_matches_window(&slot.bound_source, &info);
                    let reaction_active = rt
                        .reaction_until
                        .get(&slot.instance_id)
                        .is_some_and(|until| Instant::now() < *until);
                    let entry = rt
                        .instance_statuses
                        .entry(slot.instance_id.clone())
                        .or_insert_with(|| default_status_for(&slot.instance_id));
                    entry.active_app = active_app.clone();
                    entry.dnd_active = dnd;
                    entry.coding_streak_secs = streak;
                    entry.play_chime = false;
                    entry.chime_kind = None;

                    if dnd {
                        entry.state = PetState::Sleep;
                        entry.bubble_text = None;
                    } else if reaction_active {
                        // Preserve ongoing feed/pat/fetch celebration or chase bubble while updating active_app
                    } else if matched_slot {
                        entry.state = eval.state;
                        entry.bubble_text = eval.bubble_text.clone();
                    } else if !matches!(entry.state, PetState::Thinking | PetState::Celebrate | PetState::Error | PetState::Talk) {
                        // Keep other specialist pets idle when user is focused on a different tool
                        entry.state = PetState::Idle;
                    }

                    let snapshot = entry.clone();
                    if slot.instance_id == "primary" {
                        rt.status = snapshot.clone();
                    }
                    emit_status(&app_win, &snapshot);
                }
            };
        }
    });

    // 2. Webhook Event Loop (routes to matching multi-pet slots by bound_source)
    let app_hook = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(payload) = hook_rx.recv().await {
            let Some(state) = app_hook.try_state::<AppState>() else {
                continue;
            };
            let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
            let eval = rules::evaluate_webhook_event(&payload, &cfg.custom_agents);
            let slots = effective_slots(&cfg);

            if let Ok(mut rt) = state.runtime.lock() {
                let is_fs = rt
                    .current_window
                    .as_ref()
                    .map(|w| w.is_fullscreen)
                    .unwrap_or(false);
                let dnd = rt.sanity.is_dnd_active(&cfg.sanity, is_fs);

                let matching_slots: Vec<ActivePetSlot> = slots
                    .iter()
                    .filter(|s| s.enabled && rules::slot_matches_source(&s.bound_source, &payload.source))
                    .cloned()
                    .collect();

                // Fallback to primary slot if no specialist slot matched
                let targets = if matching_slots.is_empty() {
                    slots.into_iter().take(1).collect()
                } else {
                    matching_slots
                };

                for (i, slot) in targets.into_iter().enumerate() {
                    let manifest = active_manifest(&state.data_dir, &slot.pet_id);
                    let bubble = eval
                        .bubble_text
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| rt.ai_guard.pick_canned(&manifest, eval.event_key));

                    if i == 0 {
                        rt.last_event_text = Some(format!("{}: {}", payload.source, bubble));
                    }

                    let entry = rt
                        .instance_statuses
                        .entry(slot.instance_id.clone())
                        .or_insert_with(|| default_status_for(&slot.instance_id));
                    entry.dnd_active = dnd;

                    if !dnd && cfg.sanity.agent_alerts_enabled {
                        entry.state = eval.state;
                        entry.bubble_text = Some(bubble);
                        // Play chime once (on the first matching pet) so multiple pets don't echo audio
                        entry.play_chime = i == 0 && cfg.sanity.sound_enabled && eval.chime_kind.is_some();
                        entry.chime_kind = eval.chime_kind.clone();
                        let hold_secs = match payload.event {
                            WebhookEventKind::Thinking => 90,
                            WebhookEventKind::NeedsApproval => 120,
                            WebhookEventKind::Error => 12,
                            WebhookEventKind::Done | WebhookEventKind::Custom => 8,
                        };
                        let snapshot = entry.clone();
                        if slot.instance_id == "primary" {
                            rt.status = snapshot.clone();
                        }
                        rt.reaction_until.insert(
                            slot.instance_id.clone(),
                            Instant::now() + Duration::from_secs(hold_secs),
                        );
                        emit_status(&app_hook, &snapshot);
                    }
                }
            };
        }
    });

    // 3. Core Sanity Ticker (10s cadence — nudges primary pet)
    let app_sanity = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(10));
        loop {
            interval.tick().await;
            let Some(state) = app_sanity.try_state::<AppState>() else {
                continue;
            };
            let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
            let primary_slot = effective_slots(&cfg).into_iter().next();
            let primary_pet_id = primary_slot
                .as_ref()
                .map(|s| s.pet_id.clone())
                .unwrap_or_else(|| cfg.active_pet_id.clone());
            let primary_instance = primary_slot
                .as_ref()
                .map(|s| s.instance_id.clone())
                .unwrap_or_else(|| "primary".to_string());
            let manifest = active_manifest(&state.data_dir, &primary_pet_id);
            let is_fs = state.os_adapter.is_foreground_fullscreen();

            if let Ok(mut rt) = state.runtime.lock() {
                let custom_breaks = manifest
                    .personality
                    .canned_responses
                    .get("break")
                    .map(|v| v.as_slice());
                let is_coding = rt.is_coding_app;
                let nudge = rt
                    .sanity
                    .tick(10, is_coding, is_fs, &cfg.sanity, custom_breaks);
                let dnd = rt.sanity.is_dnd_active(&cfg.sanity, is_fs);
                let streak = rt.sanity.coding_streak_secs;
                rt.status.coding_streak_secs = streak;
                rt.status.dnd_active = dnd;

                if let Some(n) = nudge {
                    let entry = rt
                        .instance_statuses
                        .entry(primary_instance.clone())
                        .or_insert_with(|| default_status_for(&primary_instance));
                    entry.coding_streak_secs = streak;
                    entry.dnd_active = dnd;
                    entry.state = PetState::Talk;
                    entry.bubble_text = Some(n.message);
                    entry.play_chime = cfg.sanity.sound_enabled;
                    entry.chime_kind = Some("break".into());
                    let snapshot = entry.clone();
                    rt.status = snapshot.clone();
                    emit_status(&app_sanity, &snapshot);
                }
            };

            // Gentle cozy pet care decay (never punishes, floors at 15 hunger / 20 mood)
            let now_unix = models::now_unix_secs();
            let mut updated_care_cfg: Option<AppConfig> = None;
            let mut primary_hunger: u8 = 85;
            if let Ok(mut cfg_w) = state.config.write() {
                let slot_ids: Vec<String> = effective_slots(&cfg_w)
                    .into_iter()
                    .map(|s| s.instance_id)
                    .collect();
                let mut changed = false;
                for sid in slot_ids {
                    let care = cfg_w.pet_care.entry(sid.clone()).or_default();
                    if care.apply_cozy_decay(now_unix) {
                        changed = true;
                    }
                    if sid == primary_instance {
                        primary_hunger = care.hunger;
                    }
                }
                if changed {
                    let _ = config::save_config(&state.data_dir, &cfg_w);
                    updated_care_cfg = Some(cfg_w.clone());
                }
            }
            if let Some(ref updated) = updated_care_cfg {
                let _ = app_sanity.emit("config-updated", updated);
            }

            if primary_hunger <= 30 {
                if let Ok(mut rt) = state.runtime.lock() {
                    if !rt.status.dnd_active
                        && now_unix.saturating_sub(rt.last_hungry_nudge_unix) >= 1800
                    {
                        rt.last_hungry_nudge_unix = now_unix;
                        let entry = rt
                            .instance_statuses
                            .entry(primary_instance.clone())
                            .or_insert_with(|| default_status_for(&primary_instance));
                        entry.state = PetState::Talk;
                        entry.bubble_text = Some(
                            "My tummy's rumbling... hover me for a quick snack!".to_string(),
                        );
                        entry.play_chime = false;
                        entry.chime_kind = None;
                        let snapshot = entry.clone();
                        rt.status = snapshot.clone();
                        emit_status(&app_sanity, &snapshot);
                    }
                }
            }
        }
    });

    // 4. Unified 60Hz Overlay Interaction Loop:
    //    (a) Smooth hardware cursor-driven pet drag + live dangling tilt events
    //    (b) Desktop toy/food parabolic physics, bounce counting, grab-and-fling, and Ready hit-testing
    //    (c) Pixel-accurate click-through hit-testing with leave hysteresis (~32ms cadence)
    //    (d) Automatic reaction expiry so Celebrate naturally transitions back to Coding/Idle
    let app_hit = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(16));
        let mut tick_count: u64 = 0;
        loop {
            interval.tick().await;
            tick_count = tick_count.wrapping_add(1);
            let Some(state) = app_hit.try_state::<AppState>() else {
                continue;
            };

            // (a) Active Smooth Cursor Drag
            let mut dragged_label: Option<String> = None;
            let mut release_drag = false;
            let mut drag_motion_emit: Option<(String, OverlayDragMotionEvent)> = None;
            if let Ok(mut guard) = state.active_drag.lock() {
                if let Some(drag) = guard.as_mut() {
                    dragged_label = Some(drag.label.clone());
                    if state.os_adapter.is_primary_mouse_button_down() == Some(false) {
                        release_drag = true;
                    } else if let Some(win) = app_hit.get_webview_window(&drag.label) {
                        if let Some((cx, cy)) = nonblocking_cursor_pos(&*state.os_adapter, &win) {
                            let now = Instant::now();
                            let dt = safety::safe_clamp(
                                now.duration_since(drag.last_sample_at).as_secs_f64(),
                                0.004,
                                0.08,
                            );
                            drag.last_sample_at = now;

                            if !drag.moved {
                                let dist = (cx - drag.start_cursor_x).hypot(cy - drag.start_cursor_y);
                                if dist > 5.0 * drag.dpr {
                                    drag.moved = true;
                                    drag_motion_emit = Some((
                                        drag.label.clone(),
                                        OverlayDragMotionEvent {
                                            instance_id: drag.instance_id.clone(),
                                            dragging: true,
                                            tilt_deg: 0.0,
                                            lifted_high: false,
                                        },
                                    ));
                                }
                            }

                            if drag.moved {
                                let mut target_x = cx - drag.offset_x;
                                let mut target_y = cy - drag.offset_y;
                                let mut lifted_high = false;

                                // Clamp sprite cleanly inside active monitor under cursor (allowing negative window Y so sprite reaches y=0!)
                                if let Some(wa) = monitor_work_area_for_point(&win, cx, cy, false) {
                                    let dpr = wa.dpr.max(0.5);
                                    drag.dpr = dpr;
                                    let raw_min_x = wa.x - drag.sprite_left_logical * dpr;
                                    let raw_max_x =
                                        (wa.x + wa.width) - drag.sprite_right_logical * dpr;
                                    let raw_min_y = wa.y - drag.sprite_top_logical * dpr;
                                    let raw_max_y =
                                        (wa.y + wa.height) - drag.sprite_bottom_logical * dpr
                                            + 8.0 * dpr;
                                    let (min_x, max_x) =
                                        safety::safe_bounds_pair(raw_min_x, raw_max_x, raw_min_x);
                                    let (min_y, max_y) =
                                        safety::safe_bounds_pair(raw_min_y, raw_max_y, raw_max_y);
                                    target_x = safety::safe_clamp(target_x, min_x, max_x);
                                    target_y = safety::safe_clamp(target_y, min_y, max_y);
                                    lifted_high = target_y < max_y - 220.0 * dpr;
                                }

                                let dx = target_x - drag.last_x;
                                let dy = target_y - drag.last_y;
                                if dx.abs() > 0.5 || dy.abs() > 0.5 {
                                    let dpr = drag.dpr.max(0.5);
                                    let max_vel = 1150.0 * dpr;
                                    let inst_vx = safety::safe_clamp(dx / dt, -max_vel, max_vel);
                                    let inst_vy = safety::safe_clamp(dy / dt, -max_vel, max_vel);
                                    drag.vx = drag.vx * 0.55 + inst_vx * 0.45;
                                    drag.vy = drag.vy * 0.55 + inst_vy * 0.45;
                                    drag.last_x = target_x;
                                    drag.last_y = target_y;
                                    drag.last_moved_at = now;
                                    let _ = win.set_position(tauri::Position::Physical(
                                        tauri::PhysicalPosition::new(
                                            target_x.round() as i32,
                                            target_y.round() as i32,
                                        ),
                                    ));
                                } else {
                                    drag.vx *= 0.72;
                                    drag.vy *= 0.72;
                                }

                                drag.motion_tick = drag.motion_tick.wrapping_add(1);
                                if drag.motion_tick.is_multiple_of(3) {
                                    let dpr = drag.dpr.max(0.5);
                                    let tilt_deg = safety::safe_clamp(
                                        -(drag.vx / dpr) / 48.0,
                                        -16.0,
                                        16.0,
                                    );
                                    drag_motion_emit = Some((
                                        drag.label.clone(),
                                        OverlayDragMotionEvent {
                                            instance_id: drag.instance_id.clone(),
                                            dragging: true,
                                            tilt_deg,
                                            lifted_high,
                                        },
                                    ));
                                }
                            }
                        }
                    } else {
                        release_drag = true;
                    }
                }
            }
            if let Some((target_label, motion)) = drag_motion_emit {
                let _ = app_hit.emit_to(&target_label, "overlay-drag-motion", motion);
            }
            if release_drag {
                finish_active_drag(&app_hit, &state, None);
            }

            // (b) Desktop Toy & Food Physics (60Hz only while active)
            let mut expired_toy: Option<DesktopToyEvent> = None;
            let mut toy_emit_visual: Option<DesktopToyEvent> = None;
            let mut toy_emit_owner: Option<DesktopToyEvent> = None;
            let mut release_grabbed_toy = false;
            let mut finish_eating_owner: Option<String> = None;
            if let Ok(mut guard) = state.desktop_toy.lock() {
                if let Some(toy) = guard.as_mut() {
                    let ready_expired = toy.phase == ToyPhase::Ready
                        && toy.ready_until.is_some_and(|until| Instant::now() >= until);
                    let overall_expired = toy.phase != ToyPhase::Ready
                        && toy.phase != ToyPhase::Grabbed
                        && toy.spawned_at.elapsed() > Duration::from_secs(25);

                    if ready_expired || overall_expired {
                        expired_toy = Some(toy.to_event(false));
                        *guard = None;
                    } else {
                        let now = Instant::now();
                        let dt = safety::safe_clamp(
                            now.duration_since(toy.last_tick_at).as_secs_f64(),
                            0.004,
                            0.05,
                        );
                        toy.last_tick_at = now;
                        let dpr = if toy.dpr.is_finite() {
                            toy.dpr.max(0.5)
                        } else {
                            1.0
                        };
                        toy.dpr = dpr;
                        let toy_half = (TOY_WINDOW_LOGICAL_SIZE * 0.5) * dpr;
                        let mut settled_just_now = false;

                        match toy.phase {
                            ToyPhase::Flying | ToyPhase::Settled => {
                                let was_settled = toy.phase == ToyPhase::Settled;
                                if !was_settled {
                                    let gravity = match toy.mode {
                                        DesktopPropMode::Toy => 1720.0,
                                        DesktopPropMode::Food => 1650.0,
                                    };
                                    let restitution = match toy.mode {
                                        DesktopPropMode::Toy => 0.62,
                                        DesktopPropMode::Food => 0.40,
                                    };
                                    toy.vy = (toy.vy + gravity * dpr * dt).min(1600.0 * dpr);
                                    toy.x += toy.vx * dt;
                                    toy.y += toy.vy * dt;

                                    if toy.x <= toy.min_x {
                                        toy.x = toy.min_x;
                                        toy.vx = toy.vx.abs() * 0.72;
                                    } else if toy.x >= toy.max_x {
                                        toy.x = toy.max_x;
                                        toy.vx = -toy.vx.abs() * 0.72;
                                    }

                                    if toy.y <= toy.min_y {
                                        toy.y = toy.min_y;
                                        if toy.vy < 0.0 {
                                            toy.vy = -toy.vy * 0.4;
                                        }
                                    }

                                    if toy.y >= toy.floor_y {
                                        toy.y = toy.floor_y;
                                        if toy.vy.abs() > 140.0 * dpr {
                                            toy.bounces = toy.bounces.saturating_add(1);
                                            toy.vy = -toy.vy.abs() * restitution;
                                            toy.vx *= if toy.mode == DesktopPropMode::Food {
                                                0.72
                                            } else {
                                                0.87
                                            };
                                        } else {
                                            if toy.bounces == 0 {
                                                toy.bounces = 1;
                                            }
                                            toy.vy = 0.0;
                                            toy.vx *= if toy.mode == DesktopPropMode::Food {
                                                0.82
                                            } else {
                                                0.91
                                            };
                                            if toy.vx.abs() < 16.0 * dpr {
                                                toy.vx = 0.0;
                                                toy.phase = ToyPhase::Settled;
                                                settled_just_now = true;
                                            }
                                        }
                                    }

                                    let spin_factor = if toy.mode == DesktopPropMode::Food {
                                        0.35
                                    } else {
                                        0.85
                                    };
                                    toy.rotation = (toy.rotation + (toy.vx / dpr) * dt * spin_factor)
                                        .rem_euclid(360.0);

                                    if let Some(toy_win) = app_hit.get_webview_window("toy") {
                                        let _ = toy_win.set_position(tauri::Position::Physical(
                                            tauri::PhysicalPosition::new(
                                                (toy.x - toy_half).round() as i32,
                                                (toy.y - toy_half).round() as i32,
                                            ),
                                        ));
                                    }
                                }
                            }
                            ToyPhase::Carried => {
                                let pet_label = window_label_for_slot(&toy.owner_instance_id);
                                if let Some(pet_win) = app_hit.get_webview_window(&pet_label) {
                                    if let Some((px, py)) =
                                        nonblocking_window_pos(&*state.os_adapter, &pet_win)
                                    {
                                        let sprite_rect =
                                            live_sprite_rect(&state, &toy.owner_instance_id);
                                        let facing_left = toy.home_x < px as f64;
                                        let (mouth_x, mouth_y) = physics::compute_mouth_position(
                                            px as f64,
                                            py as f64,
                                            sprite_rect,
                                            facing_left,
                                            dpr,
                                        );
                                        if (mouth_x - toy.x).abs() > 0.5
                                            || (mouth_y - toy.y).abs() > 0.5
                                        {
                                            toy.x = mouth_x;
                                            toy.y = mouth_y;
                                            if let Some(toy_win) = app_hit.get_webview_window("toy")
                                            {
                                                let _ = toy_win.set_position(
                                                    tauri::Position::Physical(
                                                        tauri::PhysicalPosition::new(
                                                            (toy.x - toy_half).round() as i32,
                                                            (toy.y - toy_half).round() as i32,
                                                        ),
                                                    ),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                            ToyPhase::Eating => {
                                if toy.eating_until.is_some_and(|until| now >= until) {
                                    finish_eating_owner = Some(toy.owner_instance_id.clone());
                                }
                            }
                            ToyPhase::Ready => {
                                // Only make the toy window interactive when cursor is right on the toy sprite
                                if let Some(toy_win) = app_hit.get_webview_window("toy") {
                                    if let Some((cx, cy)) =
                                        nonblocking_cursor_pos(&*state.os_adapter, &toy_win)
                                    {
                                        let dist = (cx - toy.x).hypot(cy - toy.y);
                                        let want_ignore = dist > 38.0 * dpr;
                                        if toy.toy_last_ignore != Some(want_ignore)
                                            && toy_win.set_ignore_cursor_events(want_ignore).is_ok()
                                        {
                                            toy.toy_last_ignore = Some(want_ignore);
                                        }
                                    }
                                }
                            }
                            ToyPhase::Grabbed => {
                                if state.os_adapter.is_primary_mouse_button_down() == Some(false) {
                                    release_grabbed_toy = true;
                                } else if let Some(toy_win) = app_hit.get_webview_window("toy") {
                                    if let Some((cx, cy)) =
                                        nonblocking_cursor_pos(&*state.os_adapter, &toy_win)
                                    {
                                        if !toy.grab_moved {
                                            let d = (cx - toy.grab_start_x)
                                                .hypot(cy - toy.grab_start_y);
                                            if d > 6.0 * dpr {
                                                toy.grab_moved = true;
                                            }
                                        }
                                        let nx = safety::safe_clamp(cx, toy.min_x, toy.max_x);
                                        let ny = safety::safe_clamp(cy, toy.min_y, toy.floor_y);
                                        let dx = nx - toy.x;
                                        let dy = ny - toy.y;
                                        let max_v = 1400.0 * dpr;
                                        let inst_vx = safety::safe_clamp(dx / dt, -max_v, max_v);
                                        let inst_vy = safety::safe_clamp(dy / dt, -max_v, max_v);
                                        toy.vx = toy.vx * 0.45 + inst_vx * 0.55;
                                        toy.vy = toy.vy * 0.45 + inst_vy * 0.55;
                                        if dx.abs() > 0.5 || dy.abs() > 0.5 {
                                            toy.x = nx;
                                            toy.y = ny;
                                            let _ = toy_win.set_position(tauri::Position::Physical(
                                                tauri::PhysicalPosition::new(
                                                    (toy.x - toy_half).round() as i32,
                                                    (toy.y - toy_half).round() as i32,
                                                ),
                                            ));
                                        }
                                    }
                                }
                            }
                        }

                        toy.emit_counter = toy.emit_counter.wrapping_add(1);
                        let is_active_motion = matches!(
                            toy.phase,
                            ToyPhase::Flying | ToyPhase::Carried | ToyPhase::Grabbed
                        );
                        if settled_just_now {
                            let ev = toy.to_event(true);
                            toy_emit_visual = Some(ev.clone());
                            toy_emit_owner = Some(ev);
                        } else if is_active_motion {
                            // 60Hz spin updates directly to the lightweight toy window; owner gets sparse updates
                            let ev = toy.to_event(true);
                            toy_emit_visual = Some(ev.clone());
                            if toy.emit_counter.is_multiple_of(3) {
                                toy_emit_owner = Some(ev);
                            }
                        }
                    }
                }
            }
            if release_grabbed_toy {
                finish_toy_grab(&app_hit, &state);
            } else if let Some(owner_id) = finish_eating_owner {
                let _ = finalize_food_eat(&app_hit, &state, &owner_id);
                emit_pet_motion_state(
                    &app_hit,
                    &PetMotionStateEvent {
                        instance_id: owner_id,
                        walking: false,
                        facing_left: false,
                        falling: false,
                        landed: false,
                        chasing: false,
                        eating: false,
                        burst_text: Some("Yum! 💖".to_string()),
                        squish: true,
                    },
                );
            } else if let Some(exp) = expired_toy {
                hide_toy_window_and_mark_idle(&app_hit, Some(&state));
                emit_toy_state(&app_hit, &exp);
            } else {
                if let Some(ev) = toy_emit_visual {
                    let _ = app_hit.emit_to("toy", "toy-state", &ev);
                }
                if let Some(ev) = toy_emit_owner {
                    let owner_label = window_label_for_slot(&ev.owner_instance_id);
                    let _ = app_hit.emit_to(&owner_label, "toy-state", &ev);
                }
            }

            // (e) Native Rust 60Hz Pet Gravity, Toss Bounce, Autonomous Roaming & Atomic Toy Fetch
            let cfg_snap = state
                .config
                .read()
                .map(|c| (c.gravity_enabled, c.roaming_enabled))
                .unwrap_or((true, true));
            let toy_snapshot = state
                .desktop_toy
                .lock()
                .ok()
                .and_then(|g| g.clone());

            let mut motion_emits: Vec<PetMotionStateEvent> = Vec::new();
            let mut toy_catch_transition: Option<(String, DesktopPropMode, bool)> = None;
            let mut fetch_complete_owner: Option<String> = None;

            for (label, win) in app_hit.webview_windows() {
                if label != "overlay" && !label.starts_with("overlay-") {
                    continue;
                }
                if dragged_label.as_deref() == Some(label.as_str()) {
                    continue;
                }
                let Some((wx, wy, ww, wh)) = nonblocking_window_rect(&*state.os_adapter, &win)
                else {
                    continue;
                };
                let instance_id = if label == "overlay" {
                    "primary"
                } else {
                    label.strip_prefix("overlay-").unwrap_or("primary")
                };

                let sprite_rect = live_sprite_rect(&state, instance_id);
                let Some(wa) = monitor_work_area_for_point(
                    &win,
                    wx as f64 + ww as f64 * 0.5,
                    wy as f64 + wh as f64 * 0.5,
                    false,
                ) else {
                    continue;
                };
                let bounds = physics::compute_pet_bounds(wa, ww as f64, sprite_rect);
                let dpr = bounds.scale_factor;

                let ui_paused = state
                    .pet_paused
                    .read()
                    .ok()
                    .and_then(|m| m.get(instance_id).copied())
                    .unwrap_or(false);
                let state_paused = state
                    .runtime
                    .lock()
                    .ok()
                    .and_then(|rt| {
                        rt.instance_statuses
                            .get(instance_id)
                            .map(|st| physics::is_state_pausing_roaming(st.dnd_active, st.state))
                    })
                    .unwrap_or(false);
                let paused = ui_paused || state_paused;

                let active_toy_for_pet = toy_snapshot
                    .as_ref()
                    .filter(|t| t.owner_instance_id == instance_id);
                let chasing = active_toy_for_pet
                    .is_some_and(|t| matches!(t.phase, ToyPhase::Flying | ToyPhase::Settled | ToyPhase::Carried));
                let eating = active_toy_for_pet.is_some_and(|t| t.phase == ToyPhase::Eating);

                let half_sprite_center_x =
                    (sprite_rect.x + sprite_rect.width * 0.5) * dpr;
                let chase_target = active_toy_for_pet.and_then(|t| match t.phase {
                    ToyPhase::Flying | ToyPhase::Settled => Some(physics::ChaseTarget {
                        target_x: t.x - half_sprite_center_x,
                        speed_multiplier: if t.mode == DesktopPropMode::Food {
                            2.8
                        } else {
                            3.6
                        },
                        stop_tolerance_logical: if t.mode == DesktopPropMode::Food {
                            28.0
                        } else {
                            22.0
                        },
                    }),
                    ToyPhase::Carried => Some(physics::ChaseTarget {
                        target_x: t.home_x,
                        speed_multiplier: 2.7,
                        stop_tolerance_logical: 20.0,
                    }),
                    _ => None,
                });

                let now = Instant::now();
                let mut set_pos_to: Option<(i32, i32)> = None;
                let mut arrived_chase = false;
                let mut next_body_x = wx as f64;

                if let Ok(mut bodies) = state.pet_bodies.lock() {
                    let entry = bodies.entry(instance_id.to_string()).or_insert_with(|| {
                        let grounded = (wy as f64) >= bounds.floor_y - 2.0;
                        PetBodyRuntime {
                            body: physics::PetPhysicsBody::new(
                                wx as f64,
                                wy as f64,
                                grounded,
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_nanos() as u64)
                                    .unwrap_or(0x9e37_79b9_7f4a_7c15),
                            ),
                            last_tick_at: now,
                            last_walking: false,
                            last_facing_left: false,
                            last_falling: false,
                            last_chasing: false,
                            last_eating: false,
                        }
                    });

                    // Sync if OS moved window externally while supposedly grounded
                    if entry.body.grounded
                        && !chasing
                        && ((entry.body.x - wx as f64).abs() > 8.0
                            || (entry.body.y - wy as f64).abs() > 8.0)
                    {
                        entry.body.x = wx as f64;
                        entry.body.y = wy as f64;
                        entry.body.grounded = (wy as f64) >= bounds.floor_y - 2.0;
                    }

                    let fast = physics::needs_fast_tick(
                        &entry.body,
                        bounds,
                        cfg_snap.0,
                        chasing,
                    );
                    if !fast && !tick_count.is_multiple_of(2) {
                        continue;
                    }
                    let dt = safety::safe_clamp(
                        now.duration_since(entry.last_tick_at).as_secs_f64(),
                        0.004,
                        0.08,
                    );
                    entry.last_tick_at = now;

                    let step = physics::step_pet_body(
                        &mut entry.body,
                        bounds,
                        physics::PetPhysicsOptions {
                            gravity_enabled: cfg_snap.0,
                            roaming_enabled: cfg_snap.1,
                            paused: paused || eating,
                            chase_target,
                        },
                        dt,
                    );
                    arrived_chase = step.arrived_at_chase_target;
                    next_body_x = entry.body.x;

                    if step.moved {
                        set_pos_to = Some((
                            entry.body.x.round() as i32,
                            entry.body.y.round() as i32,
                        ));
                    }

                    let changed = step.walking != entry.last_walking
                        || entry.body.facing_left != entry.last_facing_left
                        || step.falling != entry.last_falling
                        || chasing != entry.last_chasing
                        || eating != entry.last_eating
                        || step.landed;

                    if changed {
                        entry.last_walking = step.walking;
                        entry.last_facing_left = entry.body.facing_left;
                        entry.last_falling = step.falling;
                        entry.last_chasing = chasing;
                        entry.last_eating = eating;
                        motion_emits.push(PetMotionStateEvent {
                            instance_id: instance_id.to_string(),
                            walking: step.walking,
                            facing_left: entry.body.facing_left,
                            falling: step.falling,
                            landed: step.landed,
                            chasing,
                            eating,
                            burst_text: None,
                            squish: false,
                        });
                    }
                }

                if let Some((tx, ty)) = set_pos_to {
                    let _ = win.set_position(tauri::Position::Physical(
                        tauri::PhysicalPosition::new(tx, ty),
                    ));
                }

                if let Some(t) = active_toy_for_pet {
                    match t.phase {
                        ToyPhase::Flying | ToyPhase::Settled => {
                            let elapsed_ms = t.spawned_at.elapsed().as_millis() as u64;
                            let can_catch = models::compute_prop_can_catch(
                                t.mode,
                                t.phase,
                                elapsed_ms,
                                t.bounces,
                            );
                            if can_catch {
                                let pet_center_x = next_body_x + half_sprite_center_x;
                                let reach = if t.mode == DesktopPropMode::Food {
                                    56.0
                                } else {
                                    48.0
                                } * dpr;
                                let horiz_close =
                                    arrived_chase || (pet_center_x - t.x).abs() <= reach;
                                let vert_close = t.y >= t.floor_y - 90.0 * dpr;
                                if horiz_close && vert_close {
                                    toy_catch_transition = Some((
                                        instance_id.to_string(),
                                        t.mode,
                                        t.x < pet_center_x,
                                    ));
                                }
                            }
                        }
                        ToyPhase::Carried => {
                            let timed_out = t
                                .return_started_at
                                .is_some_and(|s| now.duration_since(s) > Duration::from_secs(5));
                            if arrived_chase || timed_out {
                                fetch_complete_owner = Some(instance_id.to_string());
                            }
                        }
                        _ => {}
                    }
                }
            }

            if let Some((owner_id, mode, face_left)) = toy_catch_transition {
                let emitted = if let Ok(mut guard) = state.desktop_toy.lock() {
                    if let Some(toy) = guard.as_mut() {
                        if toy.owner_instance_id == owner_id
                            && matches!(toy.phase, ToyPhase::Flying | ToyPhase::Settled)
                        {
                            toy.vx = 0.0;
                            toy.vy = 0.0;
                            if mode == DesktopPropMode::Food {
                                toy.phase = ToyPhase::Eating;
                                toy.eating_until = Some(Instant::now() + Duration::from_millis(780));
                            } else {
                                toy.phase = ToyPhase::Carried;
                                toy.return_started_at = Some(Instant::now());
                            }
                            Some(toy.to_event(true))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(ev) = emitted {
                    emit_toy_state(&app_hit, &ev);
                    if mode == DesktopPropMode::Food {
                        motion_emits.push(PetMotionStateEvent {
                            instance_id: owner_id,
                            walking: false,
                            facing_left: face_left,
                            falling: false,
                            landed: false,
                            chasing: false,
                            eating: true,
                            burst_text: Some("Nom nom! ✨".to_string()),
                            squish: false,
                        });
                    }
                }
            }

            if let Some(owner_id) = fetch_complete_owner {
                let _ = finalize_toy_fetch_to_ready(&app_hit, &state, &owner_id);
                motion_emits.push(PetMotionStateEvent {
                    instance_id: owner_id,
                    walking: false,
                    facing_left: false,
                    falling: false,
                    landed: false,
                    chasing: false,
                    eating: false,
                    burst_text: Some("+18 Mood 💖 · Fling!".to_string()),
                    squish: true,
                });
            }

            for ev in motion_emits {
                emit_pet_motion_state(&app_hit, &ev);
            }

            if tick_count.is_multiple_of(60) {
                let toy_inactive = state
                    .desktop_toy
                    .lock()
                    .map(|g| g.is_none())
                    .unwrap_or(false);
                if toy_inactive {
                    let stale_hidden = state
                        .toy_hidden_since
                        .lock()
                        .ok()
                        .and_then(|g| {
                            g.map(|since| {
                                since.elapsed() >= Duration::from_secs(TOY_IDLE_DESTROY_SECS)
                            })
                        })
                        .unwrap_or(false);
                    if stale_hidden {
                        if let Ok(mut g) = state.toy_hidden_since.lock() {
                            *g = None;
                        }
                        if let Some(toy_win) = app_hit.get_webview_window("toy") {
                            safety::invalidate_cached_hwnd("toy");
                            let _ = toy_win.destroy();
                        }
                    }
                }
            }

            // (d) Reaction expiry check (~500ms cadence): return finished reactions to Coding/Idle
            if tick_count.is_multiple_of(30) {
                let mut expired_updates: Vec<PetRuntimeStatus> = Vec::new();
                if let Ok(mut rt) = state.runtime.lock() {
                    let now = Instant::now();
                    let expired_ids: Vec<String> = rt
                        .reaction_until
                        .iter()
                        .filter(|(_, until)| now >= **until)
                        .map(|(id, _)| id.clone())
                        .collect();
                    let fallback_state = if rt.is_coding_app {
                        PetState::Coding
                    } else {
                        PetState::Idle
                    };
                    for id in expired_ids {
                        rt.reaction_until.remove(&id);
                        if let Some(entry) = rt.instance_statuses.get_mut(&id) {
                            if !entry.dnd_active
                                && matches!(
                                    entry.state,
                                    PetState::Celebrate
                                        | PetState::Walk
                                        | PetState::Thinking
                                        | PetState::Error
                                        | PetState::Talk
                                )
                            {
                                entry.state = fallback_state;
                                entry.play_chime = false;
                                entry.chime_kind = None;
                                let snap = entry.clone();
                                if id == "primary" {
                                    rt.status = snap.clone();
                                }
                                expired_updates.push(snap);
                            }
                        }
                    }
                }
                for snap in expired_updates {
                    emit_status(&app_hit, &snap);
                }
            }

            // (c) Pixel-Accurate Click-Through Hit-Testing (~32ms cadence with leave hysteresis)
            if !tick_count.is_multiple_of(2) {
                continue;
            }
            let shared_cursor = state.os_adapter.cursor_screen_pos();
            for (label, win) in app_hit.webview_windows() {
                if label != "overlay" && !label.starts_with("overlay-") {
                    continue;
                }
                if dragged_label.as_deref() == Some(label.as_str()) {
                    continue;
                }
                let Some((wx, wy)) = nonblocking_window_pos(&*state.os_adapter, &win) else {
                    continue;
                };

                let instance_id = if label == "overlay" {
                    "primary"
                } else {
                    label.strip_prefix("overlay-").unwrap_or("primary")
                };

                let (rects, force_interactive, prev_ignore, outside_ticks) = state
                    .overlay_hit_regions
                    .read()
                    .ok()
                    .and_then(|map| map.get(instance_id).cloned())
                    .map(|r| (r.rects, r.force_interactive, r.last_ignore, r.outside_ticks))
                    .unwrap_or_default();

                let raw_inside = if force_interactive {
                    true
                } else {
                    let Some((cx, cy)) = shared_cursor
                        .or_else(|| nonblocking_cursor_pos(&*state.os_adapter, &win))
                    else {
                        continue;
                    };
                    let dpr = monitor_work_area_for_point(&win, wx as f64, wy as f64, false)
                        .map(|m| m.dpr)
                        .unwrap_or(1.0)
                        .max(0.5);
                    let lx = (cx - wx as f64) / dpr;
                    let ly = (cy - wy as f64) / dpr;

                    // Generous 10px pad around visible interactive elements so moving into snack tray never flickers
                    if rects.is_empty() {
                        models::point_in_hit_rects(lx, ly, &[models::default_sprite_hit_rect()], 8.0)
                    } else {
                        models::point_in_hit_rects(lx, ly, &rects, 10.0)
                    }
                };

                // Entering is instant (0ms); leaving waits 3 ticks (~96ms) so dynamic menu/tray mount never causes flicker
                let want_ignore = if raw_inside {
                    if outside_ticks > 0 {
                        if let Ok(mut map) = state.overlay_hit_regions.write() {
                            map.entry(instance_id.to_string()).or_default().outside_ticks = 0;
                        }
                    }
                    false
                } else if prev_ignore == Some(false) && outside_ticks < 3 {
                    if let Ok(mut map) = state.overlay_hit_regions.write() {
                        let e = map.entry(instance_id.to_string()).or_default();
                        e.outside_ticks = e.outside_ticks.saturating_add(1);
                    }
                    false
                } else {
                    true
                };

                if prev_ignore != Some(want_ignore)
                    && win.set_ignore_cursor_events(want_ignore).is_ok()
                {
                    if let Ok(mut map) = state.overlay_hit_regions.write() {
                        let e = map.entry(instance_id.to_string()).or_default();
                        e.last_ignore = Some(want_ignore);
                        if !want_ignore {
                            e.outside_ticks = 0;
                        }
                    }
                    if prev_ignore == Some(false) && want_ignore {
                        let _ = app_hit.emit_to(&label, "overlay-pointer-left", instance_id);
                    }
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_dir = config::default_app_data_dir();
    safety::install_crash_panic_hook(&data_dir);
    let initial_config = config::load_config(&data_dir);
    let webhook_port = initial_config.webhook.port;
    let webhook_token = Arc::new(RwLock::new(initial_config.webhook.auth_token.clone()));

    let (win_tx, win_rx) = mpsc::unbounded_channel();
    let (hook_tx, hook_rx) = mpsc::unbounded_channel();

    let os_adapter = os::create_platform_adapter();
    os_adapter.start_window_watcher(win_tx);

    let app_state = AppState {
        data_dir,
        config: RwLock::new(initial_config.clone()),
        webhook_token: webhook_token.clone(),
        runtime: Mutex::new(RuntimeMemory::default()),
        os_adapter,
        webhook_tx: hook_tx.clone(),
        overlay_hit_regions: RwLock::new(HashMap::new()),
        pet_bodies: Mutex::new(HashMap::new()),
        pet_paused: RwLock::new(HashMap::new()),
        active_drag: Mutex::new(None),
        desktop_toy: Mutex::new(None),
        toy_hidden_since: Mutex::new(None),
        latest_update: Mutex::new(None),
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        if let Some(overlay) = app.get_webview_window("overlay") {
                            let _ = overlay.show();
                            let _ = overlay.set_focusable(true);
                            let _ = overlay.set_ignore_cursor_events(false);
                            if let Some(state) = app.try_state::<AppState>() {
                                if let Ok(mut map) = state.overlay_hit_regions.write() {
                                    let e = map.entry("primary".to_string()).or_default();
                                    e.last_ignore = Some(false);
                                    e.outside_ticks = 0;
                                }
                            }
                            let _ = overlay.set_focus();
                        }
                        let _ = app.emit_to("overlay", "summon-quick-chat", ());
                    }
                })
                .build(),
        )
        .manage(app_state)
        .setup(move |app| {
            let handle = app.handle().clone();
            let _ = handle
                .global_shortcut()
                .register(initial_config.hotkey.as_str());
            let _ = setup_tray(&handle);

            let wh_state = WebhookServerState {
                tx: hook_tx.clone(),
                auth_token: webhook_token.clone(),
            };
            tauri::async_runtime::spawn(async move {
                webhook::spawn_webhook_server(webhook_port, wh_state);
            });

            // Position primary overlay slightly above bottom-right taskbar so it lands smoothly with gravity
            if let Some(overlay) = handle.get_webview_window("overlay") {
                let _ = overlay.set_ignore_cursor_events(true);
                attach_pet_overlay_guards(&handle, &overlay);
                if let Ok(Some(monitor)) = overlay.current_monitor() {
                    let wa = monitor.work_area();
                    let dpr = monitor.scale_factor();
                    let win_w = (320.0 * dpr) as i32;
                    let win_h = (340.0 * dpr) as i32;
                    let drop_offset = (100.0 * dpr) as i32;
                    let x = (wa.position.x + wa.size.width as i32 - win_w - (40.0 * dpr) as i32)
                        .max(wa.position.x + 20);
                    let y = (wa.position.y + wa.size.height as i32 - win_h - drop_offset)
                        .max(wa.position.y + 20);
                    let _ = overlay.set_position(tauri::Position::Physical(
                        tauri::PhysicalPosition::new(x, y),
                    ));
                }
            }

            // Spawn any extra configured multi-pet windows immediately
            sync_pet_windows(&handle, &initial_config);

            // Spawn Control Hub on startup ONLY during first-time onboarding; returning users stay in tray
            if !initial_config.onboarding_completed {
                build_and_open_hub_window(&handle);
            }

            let handle_update = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(5)).await;
                if let Ok(info) = updater::check_latest_release().await {
                    if info.update_available {
                        if let Some(state) = handle_update.try_state::<AppState>() {
                            if let Ok(mut guard) = state.latest_update.lock() {
                                *guard = Some(info.clone());
                            }
                        }
                        let _ = handle_update.emit("update-available", &info);
                    }
                }
            });

            spawn_background_loops(handle, win_rx, hook_rx);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_app_config,
            get_runtime_status,
            get_instance_status,
            list_running_apps,
            list_pets,
            import_petpack_file,
            export_petpack_file,
            save_custom_pet,
            upload_pet_state_asset,
            read_pet_asset,
            set_ai_api_key,
            has_ai_api_key,
            test_ai_connection,
            chat_with_pet,
            get_hook_presets,
            install_claude_hooks,
            detect_ai_integrations,
            connect_ai_integration,
            disconnect_ai_integration,
            connect_all_detected_integrations,
            capture_window_after_delay,
            get_custom_agent_command,
            trigger_test_webhook,
            trigger_manual_state,
            reset_coding_streak,
            open_hub_window,
            set_overlay_hit_rects,
            set_pet_motion_paused,
            begin_overlay_drag,
            end_overlay_drag,
            feed_pet,
            pat_pet,
            get_desktop_toy_state,
            throw_desktop_toy,
            drop_pet_food,
            catch_desktop_toy,
            start_eating_food,
            complete_food_eat,
            complete_toy_fetch,
            grab_desktop_toy,
            release_desktop_toy,
            get_app_version,
            get_cached_update_info,
            check_for_updates,
            install_app_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building VibePet");

    app.run(|_app_handle, event| {
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
            // Closing Hub or hiding overlays must keep the tray companion resident;
            // explicit tray Quit and installer relaunch set an exit code.
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::SHARED_WEBVIEW2_BROWSER_ARGS;

    #[test]
    fn tauri_conf_boots_only_overlay_with_matching_browser_args() {
        let conf_str = include_str!("../tauri.conf.json");
        let parsed: serde_json::Value = serde_json::from_str(conf_str).expect("valid tauri.conf.json");
        let windows = parsed["app"]["windows"]
            .as_array()
            .expect("app.windows array");
        assert_eq!(
            windows.len(),
            1,
            "Only the lightweight primary overlay window should boot at startup"
        );
        assert_eq!(windows[0]["label"], "overlay");
        assert_eq!(
            windows[0]["additionalBrowserArgs"].as_str(),
            Some(SHARED_WEBVIEW2_BROWSER_ARGS),
            "Static overlay additionalBrowserArgs must match dynamic builders identically"
        );
    }
}
