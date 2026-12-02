pub mod ai;
pub mod config;
pub mod integrations;
pub mod models;
pub mod os;
pub mod petpack;
pub mod rules;
pub mod sanity;
pub mod updater;
pub mod webhook;

use ai::AiBudgetGuard;
use integrations::{IntegrationActionResult, IntegrationStatus};
use models::{
    ActivePetSlot, ActiveWindowInfo, AiProvider, AppConfig, BindingRule, ChatMessage, ChatResponse,
    DesktopToyEvent, OverlayDragEndedEvent, OverlayHitRect, PetCareState, PetManifest,
    PetRuntimeStatus, PetState, PetSummary, RuleAction, RuleMatch, RunningAppInfo, SnackKind,
    ToyKind, ToyPhase, WebhookEventPayload,
};
use os::OsPlatformAdapter;
use sanity::SanityTracker;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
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
const TOY_WINDOW_LOGICAL_SIZE: f64 = 72.0;

#[derive(Debug, Clone, Default)]
pub struct OverlayHitRegion {
    pub rects: Vec<OverlayHitRect>,
    pub force_interactive: bool,
    pub last_ignore: Option<bool>,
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
}

#[derive(Debug, Clone)]
pub struct ActiveDesktopToy {
    pub owner_instance_id: String,
    pub toy_kind: ToyKind,
    pub phase: ToyPhase,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub rotation: f64,
    pub home_x: f64,
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub floor_y: f64,
    pub dpr: f64,
    pub spawned_at: Instant,
    pub last_tick_at: Instant,
    pub emit_counter: u8,
}

impl ActiveDesktopToy {
    fn to_event(&self, active: bool) -> DesktopToyEvent {
        DesktopToyEvent {
            active,
            owner_instance_id: self.owner_instance_id.clone(),
            toy_kind: self.toy_kind,
            phase: self.phase,
            x: self.x,
            y: self.y,
            floor_y: self.floor_y,
            home_x: self.home_x,
            dpr: self.dpr,
            rotation: self.rotation,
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
    pub active_drag: Mutex<Option<ActiveOverlayDrag>>,
    pub desktop_toy: Mutex<Option<ActiveDesktopToy>>,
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
            .visible(true);

        if let Ok(win) = builder.build() {
            let _ = win.set_ignore_cursor_events(true);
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

    // Close any dynamic `overlay-*` windows whose slot was deleted
    for (label, win) in app.webview_windows() {
        if label.starts_with("overlay-") && !active_labels.contains(&label) {
            let _ = win.close();
            if let Some(instance_id) = label.strip_prefix("overlay-") {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(mut regions) = state.overlay_hit_regions.write() {
                        regions.remove(instance_id);
                    }
                }
            }
        }
    }
}

#[tauri::command]
fn get_config(state: State<AppState>) -> AppConfig {
    state.config.read().map(|c| c.clone()).unwrap_or_default()
}

#[tauri::command]
fn save_app_config(
    app: AppHandle,
    state: State<AppState>,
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

#[tauri::command]
fn open_hub_window(app: AppHandle) {
    if let Some(hub) = app.get_webview_window("hub") {
        let _ = hub.show();
        let _ = hub.unminimize();
        let _ = hub.set_focus();
    }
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
        }
    }

    // If the user held the pet still before dropping, release with zero throw momentum
    let stale_vel = drag.last_moved_at.elapsed() > std::time::Duration::from_millis(85);
    let (vx, vy) = if !drag.moved || stale_vel {
        (0.0, 0.0)
    } else {
        (drag.vx, drag.vy)
    };

    let _ = app.emit(
        "overlay-drag-ended",
        OverlayDragEndedEvent {
            instance_id: drag.instance_id,
            x: drag.last_x,
            y: drag.last_y,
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
) -> Option<(tauri::PhysicalRect<i32, u32>, f64)> {
    if let Ok(monitors) = win.available_monitors() {
        for m in monitors {
            let pos = m.position();
            let size = m.size();
            let x0 = pos.x as f64;
            let y0 = pos.y as f64;
            let x1 = x0 + size.width as f64;
            let y1 = y0 + size.height as f64;
            if px >= x0 && px <= x1 && py >= y0 && py <= y1 {
                return Some((*m.work_area(), m.scale_factor().max(0.5)));
            }
        }
    }
    win.current_monitor()
        .ok()
        .flatten()
        .map(|m| (*m.work_area(), m.scale_factor().max(0.5)))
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
    let cursor = win
        .cursor_position()
        .map_err(|e| format!("Failed reading cursor position: {e}"))?;
    let pos = win
        .outer_position()
        .map_err(|e| format!("Failed reading window position: {e}"))?;
    let dpr = win.scale_factor().unwrap_or(1.0).max(0.5);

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
    }
    let _ = win.set_ignore_cursor_events(false);

    let now = Instant::now();
    if let Ok(mut guard) = state.active_drag.lock() {
        *guard = Some(ActiveOverlayDrag {
            instance_id,
            label,
            offset_x: cursor.x - pos.x as f64,
            offset_y: cursor.y - pos.y as f64,
            start_cursor_x: cursor.x,
            start_cursor_y: cursor.y,
            last_x: pos.x as f64,
            last_y: pos.y as f64,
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
        });
    }
    Ok(())
}

#[tauri::command]
fn end_overlay_drag(app: AppHandle, state: State<AppState>, instance_id: String) {
    finish_active_drag(&app, &state, Some(&instance_id));
}

fn emit_celebrate_status(
    app: &AppHandle,
    state: &AppState,
    instance_id: &str,
    bubble: String,
    chime_kind: Option<&str>,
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
        if entry.dnd_active {
            return;
        }
        entry.state = PetState::Celebrate;
        entry.bubble_text = Some(bubble);
        entry.play_chime = sound_enabled && chime_kind.is_some();
        entry.chime_kind = chime_kind.map(|s| s.to_string());
        let snapshot = entry.clone();
        if instance_id == "primary" {
            rt.status = snapshot.clone();
        }
        emit_status(app, &snapshot);
    }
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
    emit_celebrate_status(
        &app,
        &state,
        &instance_id,
        "Purr... keep shipping, you got this!".to_string(),
        None,
    );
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

#[tauri::command]
fn throw_desktop_toy(
    app: AppHandle,
    state: State<AppState>,
    instance_id: String,
    toy_kind: ToyKind,
) -> Result<DesktopToyEvent, String> {
    let pet_label = window_label_for_slot(&instance_id);
    let pet_win = app
        .get_webview_window(&pet_label)
        .ok_or_else(|| format!("Pet window '{pet_label}' not found"))?;
    let pet_pos = pet_win
        .outer_position()
        .map_err(|e| format!("Failed reading pet position: {e}"))?;
    let pet_size = pet_win
        .outer_size()
        .map_err(|e| format!("Failed reading pet size: {e}"))?;

    let pet_center_x = pet_pos.x as f64 + pet_size.width as f64 * 0.5;
    let pet_center_y = pet_pos.y as f64 + pet_size.height as f64 * 0.72;
    let (wa, dpr) = monitor_work_area_for_point(&pet_win, pet_center_x, pet_center_y)
        .ok_or_else(|| "Unable to determine active monitor".to_string())?;

    let toy_half = (TOY_WINDOW_LOGICAL_SIZE * 0.5) * dpr;
    let min_x = wa.position.x as f64 + toy_half + 8.0 * dpr;
    let max_x = (wa.position.x + wa.size.width as i32) as f64 - toy_half - 8.0 * dpr;
    let min_y = wa.position.y as f64 + toy_half;
    let floor_y = (wa.position.y + wa.size.height as i32) as f64 - toy_half + 8.0 * dpr;

    let mid_x = wa.position.x as f64 + wa.size.width as f64 * 0.5;
    let dir = if pet_center_x >= mid_x { -1.0 } else { 1.0 };

    // Deterministic-free lively throw variation from subsec nanos
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(42);
    let jitter_x = ((nanos % 100) as f64) / 100.0;
    let jitter_y = (((nanos / 100) % 100) as f64) / 100.0;

    let vx = dir * (500.0 + jitter_x * 240.0) * dpr;
    let vy = -(590.0 + jitter_y * 170.0) * dpr;

    let start_x = pet_center_x.clamp(min_x, max_x);
    let start_y = (pet_center_y - 24.0 * dpr).clamp(min_y, floor_y);

    // Create or reuse dedicated lightweight transparent click-through "toy" window
    let toy_win = if let Some(existing) = app.get_webview_window("toy") {
        existing
    } else {
        WebviewWindowBuilder::new(&app, "toy", WebviewUrl::App("index.html#/toy".into()))
            .title("VibePet Toy")
            .inner_size(TOY_WINDOW_LOGICAL_SIZE, TOY_WINDOW_LOGICAL_SIZE)
            .resizable(false)
            .transparent(true)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .shadow(false)
            .visible(false)
            .build()
            .map_err(|e| format!("Failed creating desktop toy window: {e}"))?
    };

    let _ = toy_win.set_ignore_cursor_events(true);
    let _ = toy_win.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(
        (start_x - toy_half).round() as i32,
        (start_y - toy_half).round() as i32,
    )));
    let _ = toy_win.show();

    let now = Instant::now();
    let toy = ActiveDesktopToy {
        owner_instance_id: instance_id,
        toy_kind,
        phase: ToyPhase::Flying,
        x: start_x,
        y: start_y,
        vx,
        vy,
        rotation: 0.0,
        home_x: pet_pos.x as f64,
        min_x,
        max_x,
        min_y,
        floor_y,
        dpr,
        spawned_at: now,
        last_tick_at: now,
        emit_counter: 0,
    };
    let ev = toy.to_event(true);

    if let Ok(mut guard) = state.desktop_toy.lock() {
        *guard = Some(toy);
    }

    let _ = app.emit("toy-state", &ev);
    Ok(ev)
}

#[tauri::command]
fn catch_desktop_toy(app: AppHandle, state: State<AppState>, instance_id: String) {
    let ev = if let Ok(mut guard) = state.desktop_toy.lock() {
        if let Some(toy) = guard.as_mut() {
            if toy.owner_instance_id == instance_id {
                toy.phase = ToyPhase::Carried;
                toy.vx = 0.0;
                toy.vy = 0.0;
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
        let _ = app.emit("toy-state", &payload);
    }
}

#[tauri::command]
fn complete_toy_fetch(
    app: AppHandle,
    state: State<AppState>,
    instance_id: String,
) -> Result<PetCareState, String> {
    let taken = state
        .desktop_toy
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some(toy_win) = app.get_webview_window("toy") {
        let _ = toy_win.hide();
    }
    if let Some(t) = taken {
        let _ = app.emit("toy-state", t.to_event(false));
    }

    let now = models::now_unix_secs();
    let (care_snapshot, updated_cfg) = {
        let mut cfg = state
            .config
            .write()
            .map_err(|_| "Config lock poisoned".to_string())?;
        let care = cfg.pet_care.entry(instance_id.clone()).or_default();
        care.complete_fetch(now);
        let snap = care.clone();
        config::save_config(&state.data_dir, &cfg)?;
        (snap, cfg.clone())
    };
    let _ = app.emit("config-updated", &updated_cfg);
    emit_celebrate_status(
        &app,
        &state,
        &instance_id,
        "Caught it! Best fetch ever — throw again!".to_string(),
        Some("done"),
    );
    Ok(care_snapshot)
}

#[tauri::command]
fn get_app_version() -> String {
    updater::CURRENT_VERSION.to_string()
}

#[tauri::command]
async fn check_for_updates() -> Result<updater::UpdateInfo, String> {
    updater::check_latest_release().await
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
                open_hub_window(app.clone());
                let _ = app.emit("trigger-update-check", ());
            }
            "toggle_pet" => {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(mut cfg) = state.config.write() {
                        cfg.overlay_visible = !cfg.overlay_visible;
                        let _ = config::save_config(&state.data_dir, &cfg);
                        let updated = cfg.clone();
                        drop(cfg);
                        sync_pet_windows(app, &updated);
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
                        let snapshot = entry.clone();
                        if slot.instance_id == "primary" {
                            rt.status = snapshot.clone();
                        }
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
    //    (a) Smooth hardware cursor-driven pet drag (zero Windows Aero Snap / high-lift ceiling glitch)
    //    (b) Desktop throw-and-fetch toy parabolic physics & carried-in-mouth tracking
    //    (c) Pixel-accurate click-through hit-testing (~32ms cadence)
    let app_hit = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(16));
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
            if let Ok(mut guard) = state.active_drag.lock() {
                if let Some(drag) = guard.as_mut() {
                    dragged_label = Some(drag.label.clone());
                    if state.os_adapter.is_primary_mouse_button_down() == Some(false) {
                        release_drag = true;
                    } else if let Some(win) = app_hit.get_webview_window(&drag.label) {
                        if let Ok(cursor) = win.cursor_position() {
                            let now = Instant::now();
                            let dt = now
                                .duration_since(drag.last_sample_at)
                                .as_secs_f64()
                                .clamp(0.004, 0.08);
                            drag.last_sample_at = now;

                            if !drag.moved {
                                let dist = (cursor.x - drag.start_cursor_x)
                                    .hypot(cursor.y - drag.start_cursor_y);
                                if dist > 4.0 * drag.dpr {
                                    drag.moved = true;
                                }
                            }

                            if drag.moved {
                                let mut target_x = cursor.x - drag.offset_x;
                                let mut target_y = cursor.y - drag.offset_y;

                                // Clamp sprite cleanly inside the active monitor under cursor (allowing negative window Y so sprite reaches y=0!)
                                if let Some((wa, dpr)) =
                                    monitor_work_area_for_point(&win, cursor.x, cursor.y)
                                {
                                    drag.dpr = dpr;
                                    let min_x = wa.position.x as f64
                                        - drag.sprite_left_logical * dpr;
                                    let max_x = (wa.position.x + wa.size.width as i32) as f64
                                        - drag.sprite_right_logical * dpr;
                                    let min_y = wa.position.y as f64
                                        - drag.sprite_top_logical * dpr;
                                    let max_y = (wa.position.y + wa.size.height as i32) as f64
                                        - drag.sprite_bottom_logical * dpr
                                        + 8.0 * dpr;
                                    target_x = target_x.clamp(min_x, max_x.max(min_x));
                                    target_y = target_y.clamp(min_y, max_y.max(min_y));
                                }

                                let dx = target_x - drag.last_x;
                                let dy = target_y - drag.last_y;
                                if dx.abs() > 0.5 || dy.abs() > 0.5 {
                                    let max_vel = 1250.0 * drag.dpr;
                                    let inst_vx = (dx / dt).clamp(-max_vel, max_vel);
                                    let inst_vy = (dy / dt).clamp(-max_vel, max_vel);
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
                                }
                            }
                        }
                    } else {
                        release_drag = true;
                    }
                }
            }
            if release_drag {
                finish_active_drag(&app_hit, &state, None);
            }

            // (b) Desktop Throw-and-Fetch Toy Physics (60Hz only while active)
            let mut expired_toy: Option<DesktopToyEvent> = None;
            let mut toy_emit: Option<DesktopToyEvent> = None;
            if let Ok(mut guard) = state.desktop_toy.lock() {
                if let Some(toy) = guard.as_mut() {
                    if toy.spawned_at.elapsed() > std::time::Duration::from_secs(25) {
                        expired_toy = Some(toy.to_event(false));
                        *guard = None;
                    } else {
                        let now = Instant::now();
                        let dt = now
                            .duration_since(toy.last_tick_at)
                            .as_secs_f64()
                            .clamp(0.004, 0.05);
                        toy.last_tick_at = now;
                        let toy_half = (TOY_WINDOW_LOGICAL_SIZE * 0.5) * toy.dpr;

                        match toy.phase {
                            ToyPhase::Flying | ToyPhase::Settled => {
                                toy.vy =
                                    (toy.vy + 1750.0 * toy.dpr * dt).min(1600.0 * toy.dpr);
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
                                    if toy.vy.abs() > 160.0 * toy.dpr {
                                        toy.vy = -toy.vy.abs() * 0.58;
                                        toy.vx *= 0.86;
                                    } else {
                                        toy.vy = 0.0;
                                        toy.vx *= 0.91;
                                        if toy.vx.abs() < 14.0 * toy.dpr {
                                            toy.vx = 0.0;
                                            toy.phase = ToyPhase::Settled;
                                        }
                                    }
                                }

                                toy.rotation = (toy.rotation + (toy.vx / toy.dpr) * dt * 0.85)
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
                            ToyPhase::Carried => {
                                let pet_label = window_label_for_slot(&toy.owner_instance_id);
                                if let Some(pet_win) = app_hit.get_webview_window(&pet_label) {
                                    if let Ok(pet_pos) = pet_win.outer_position() {
                                        let facing_left = toy.home_x < pet_pos.x as f64;
                                        let mouth_x = if facing_left {
                                            pet_pos.x as f64 + 126.0 * toy.dpr
                                        } else {
                                            pet_pos.x as f64 + 194.0 * toy.dpr
                                        };
                                        let mouth_y = pet_pos.y as f64 + 278.0 * toy.dpr;
                                        toy.x = mouth_x;
                                        toy.y = mouth_y;
                                        if let Some(toy_win) = app_hit.get_webview_window("toy") {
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

                        toy.emit_counter = toy.emit_counter.wrapping_add(1);
                        if toy.emit_counter.is_multiple_of(2) {
                            toy_emit = Some(toy.to_event(true));
                        }
                    }
                }
            }
            if let Some(exp) = expired_toy {
                if let Some(toy_win) = app_hit.get_webview_window("toy") {
                    let _ = toy_win.hide();
                }
                let _ = app_hit.emit("toy-state", exp);
            } else if let Some(ev) = toy_emit {
                let _ = app_hit.emit("toy-state", ev);
            }

            // (c) Pixel-Accurate Click-Through Hit-Testing (~32ms cadence)
            if !tick_count.is_multiple_of(2) {
                continue;
            }
            for (label, win) in app_hit.webview_windows() {
                if label != "overlay" && !label.starts_with("overlay-") {
                    continue;
                }
                if dragged_label.as_deref() == Some(label.as_str()) {
                    continue;
                }
                if !win.is_visible().unwrap_or(false) {
                    continue;
                }

                let instance_id = if label == "overlay" {
                    "primary"
                } else {
                    label.strip_prefix("overlay-").unwrap_or("primary")
                };

                let (rects, force_interactive, prev_ignore) = state
                    .overlay_hit_regions
                    .read()
                    .ok()
                    .and_then(|map| map.get(instance_id).cloned())
                    .map(|r| (r.rects, r.force_interactive, r.last_ignore))
                    .unwrap_or_default();

                let want_ignore = if force_interactive {
                    false
                } else {
                    let Ok(cursor) = win.cursor_position() else {
                        continue;
                    };
                    let Ok(pos) = win.inner_position().or_else(|_| win.outer_position()) else {
                        continue;
                    };
                    let dpr = win.scale_factor().unwrap_or(1.0).max(0.5);
                    let lx = (cursor.x - pos.x as f64) / dpr;
                    let ly = (cursor.y - pos.y as f64) / dpr;

                    let inside = if rects.is_empty() {
                        models::point_in_hit_rects(lx, ly, &[models::default_sprite_hit_rect()], 4.0)
                    } else {
                        models::point_in_hit_rects(lx, ly, &rects, 4.0)
                    };
                    !inside
                };

                if prev_ignore != Some(want_ignore)
                    && win.set_ignore_cursor_events(want_ignore).is_ok()
                {
                    if let Ok(mut map) = state.overlay_hit_regions.write() {
                        map.entry(instance_id.to_string()).or_default().last_ignore =
                            Some(want_ignore);
                    }
                    if prev_ignore == Some(false) && want_ignore {
                        let _ = app_hit.emit("overlay-pointer-left", instance_id);
                    }
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_dir = config::default_app_data_dir();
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
        active_drag: Mutex::new(None),
        desktop_toy: Mutex::new(None),
    };

    tauri::Builder::default()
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
                            let _ = overlay.set_ignore_cursor_events(false);
                            if let Some(state) = app.try_state::<AppState>() {
                                if let Ok(mut map) = state.overlay_hit_regions.write() {
                                    map.entry("primary".to_string()).or_default().last_ignore =
                                        Some(false);
                                }
                            }
                            let _ = overlay.set_focus();
                        }
                        let _ = app.emit("summon-quick-chat", ());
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

            // Hide Control Hub on window close; on returning launches start silently in tray
            if let Some(hub) = handle.get_webview_window("hub") {
                if initial_config.onboarding_completed {
                    let _ = hub.hide();
                }
                let hub_clone = hub.clone();
                hub.on_window_event(move |ev| {
                    if let WindowEvent::CloseRequested { api, .. } = ev {
                        api.prevent_close();
                        let _ = hub_clone.hide();
                    }
                });
            }

            let handle_update = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                if let Ok(info) = updater::check_latest_release().await {
                    if info.update_available {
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
            begin_overlay_drag,
            end_overlay_drag,
            feed_pet,
            pat_pet,
            get_desktop_toy_state,
            throw_desktop_toy,
            catch_desktop_toy,
            complete_toy_fetch,
            get_app_version,
            check_for_updates,
            install_app_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running VibePet");
}
