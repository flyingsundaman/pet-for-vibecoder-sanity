pub mod ai;
pub mod config;
pub mod integrations;
pub mod models;
pub mod os;
pub mod petpack;
pub mod rules;
pub mod sanity;
pub mod webhook;

use ai::AiBudgetGuard;
use integrations::{IntegrationActionResult, IntegrationStatus};
use models::{
    ActiveWindowInfo, AiProvider, AppConfig, BindingRule, ChatMessage, ChatResponse, PetManifest,
    PetRuntimeStatus, PetState, PetSummary, RuleAction, RuleMatch, RunningAppInfo,
    WebhookEventPayload,
};
use os::OsPlatformAdapter;
use sanity::SanityTracker;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::mpsc;
use webhook::{HookPresets, WebhookServerState};

pub struct RuntimeMemory {
    pub current_window: Option<ActiveWindowInfo>,
    pub is_coding_app: bool,
    pub is_blacklisted: bool,
    pub last_event_text: Option<String>,
    pub status: PetRuntimeStatus,
    pub sanity: SanityTracker,
    pub ai_guard: AiBudgetGuard,
}

impl Default for RuntimeMemory {
    fn default() -> Self {
        Self {
            current_window: None,
            is_coding_app: false,
            is_blacklisted: false,
            last_event_text: None,
            status: PetRuntimeStatus {
                state: PetState::Idle,
                bubble_text: None,
                play_chime: false,
                chime_kind: None,
                active_app: None,
                dnd_active: false,
                coding_streak_secs: 0,
            },
            sanity: SanityTracker::new(),
            ai_guard: AiBudgetGuard::new(),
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
}

fn active_manifest(data_dir: &PathBuf, active_id: &str) -> PetManifest {
    petpack::list_pets(data_dir)
        .into_iter()
        .find(|p| p.id == active_id)
        .map(|p| p.manifest)
        .unwrap_or_else(petpack::builtin_default_manifest)
}

fn emit_status(app: &AppHandle, status: &PetRuntimeStatus) {
    let _ = app.emit("pet-status-changed", status);
}

#[tauri::command]
fn get_config(state: State<AppState>) -> AppConfig {
    state.config.read().map(|c| c.clone()).unwrap_or_default()
}

#[tauri::command]
fn save_app_config(
    app: AppHandle,
    state: State<AppState>,
    new_config: AppConfig,
) -> Result<AppConfig, String> {
    config::save_config(&state.data_dir, &new_config)?;

    if let Ok(mut tok) = state.webhook_token.write() {
        *tok = new_config.webhook.auth_token.clone();
    }

    // Sync launch-at-login best effort
    let autostart = app.autolaunch();
    if new_config.launch_at_login {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }

    // Toggle overlay window visibility if needed
    if let Some(overlay) = app.get_webview_window("overlay") {
        if new_config.overlay_visible {
            let _ = overlay.show();
        } else {
            let _ = overlay.hide();
        }
    }

    if let Ok(mut cfg) = state.config.write() {
        *cfg = new_config.clone();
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
        .unwrap_or(PetRuntimeStatus {
            state: PetState::Idle,
            bubble_text: None,
            play_chime: false,
            chime_kind: None,
            active_app: None,
            dnd_active: false,
            coding_streak_secs: 0,
        })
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
    let pet_dir = petpack::pets_root_dir(&state.data_dir).join(&pet_id);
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
) -> Result<ChatResponse, String> {
    let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
    let manifest = active_manifest(&state.data_dir, &cfg.active_pet_id);

    let (active_app, last_event, blacklisted) = {
        let rt = state.runtime.lock().map_err(|_| "Runtime lock poisoned")?;
        (
            rt.current_window.as_ref().map(|w| w.process_name.clone()),
            rt.last_event_text.clone(),
            rt.is_blacklisted,
        )
    };

    // Show thinking state immediately
    {
        if let Ok(mut rt) = state.runtime.lock() {
            rt.status.state = PetState::Thinking;
            rt.status.play_chime = false;
            emit_status(&app, &rt.status);
        }
    }

    // Use a temporary guard clone or take/restore around await to avoid holding Mutex across await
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
        rt.status.state = PetState::Talk;
        rt.status.bubble_text = Some(response.reply.clone());
        rt.status.play_chime = false;
        emit_status(&app, &rt.status);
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
    // Fallback for non-Windows dev preview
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
) -> Result<(), String> {
    let mut rt = state.runtime.lock().map_err(|_| "Runtime lock poisoned")?;
    rt.status.state = pet_state;
    rt.status.bubble_text = bubble_text;
    rt.status.play_chime = false;
    rt.status.chime_kind = None;
    emit_status(&app, &rt.status);
    Ok(())
}

#[tauri::command]
fn reset_coding_streak(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let mut rt = state.runtime.lock().map_err(|_| "Runtime lock poisoned")?;
    rt.sanity.reset_streak();
    rt.status.coding_streak_secs = 0;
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

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_hub = MenuItem::with_id(app, "show_hub", "Open Control Hub", true, None::<&str>)?;
    let toggle_pet = MenuItem::with_id(app, "toggle_pet", "Toggle Pet Overlay", true, None::<&str>)?;
    let toggle_dnd = MenuItem::with_id(app, "toggle_dnd", "Toggle Do Not Disturb", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit VibePet", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_hub, &toggle_pet, &toggle_dnd, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("VibePet — Vibecoder Companion")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show_hub" => open_hub_window(app.clone()),
            "toggle_pet" => {
                if let Some(overlay) = app.get_webview_window("overlay") {
                    if overlay.is_visible().unwrap_or(true) {
                        let _ = overlay.hide();
                    } else {
                        let _ = overlay.show();
                    }
                }
            }
            "toggle_dnd" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let updated = {
                        let mut cfg = state.config.write().unwrap();
                        cfg.sanity.dnd_manual = !cfg.sanity.dnd_manual;
                        let _ = config::save_config(&state.data_dir, &cfg);
                        cfg.clone()
                    };
                    if let Ok(mut rt) = state.runtime.lock() {
                        rt.status.dnd_active = updated.sanity.dnd_manual;
                        emit_status(app, &rt.status);
                    }
                    let _ = app.emit("config-updated", &updated);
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
    // 1. Active Window Event Loop
    let app_win = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(info) = win_rx.recv().await {
            let Some(state) = app_win.try_state::<AppState>() else {
                continue;
            };
            let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
            let eval = rules::evaluate_active_window(&info, &cfg.rules, &cfg.blacklist);

            if let Ok(mut rt) = state.runtime.lock() {
                let dnd = rt.sanity.is_dnd_active(&cfg.sanity, info.is_fullscreen);
                rt.current_window = Some(info.clone());
                rt.is_coding_app = eval.is_coding_app;
                rt.is_blacklisted = eval.blacklisted;
                rt.status.active_app = if eval.blacklisted {
                    None
                } else {
                    Some(info.process_name.clone())
                };
                rt.status.dnd_active = dnd;
                rt.status.state = if dnd { PetState::Sleep } else { eval.state };
                rt.status.bubble_text = if dnd { None } else { eval.bubble_text };
                rt.status.play_chime = false;
                rt.status.chime_kind = None;
                emit_status(&app_win, &rt.status);
            };
        }
    });

    // 2. Webhook Event Loop (AI Coding Agents / CLI)
    let app_hook = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(payload) = hook_rx.recv().await {
            let Some(state) = app_hook.try_state::<AppState>() else {
                continue;
            };
            let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
            let manifest = active_manifest(&state.data_dir, &cfg.active_pet_id);
            let eval = rules::evaluate_webhook_event(&payload, &cfg.custom_agents);

            if let Ok(mut rt) = state.runtime.lock() {
                let is_fs = rt
                    .current_window
                    .as_ref()
                    .map(|w| w.is_fullscreen)
                    .unwrap_or(false);
                let dnd = rt.sanity.is_dnd_active(&cfg.sanity, is_fs);

                let bubble = eval
                    .bubble_text
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| rt.ai_guard.pick_canned(&manifest, eval.event_key));

                rt.last_event_text = Some(format!("{}: {}", payload.source, bubble));
                rt.status.dnd_active = dnd;

                if !dnd && cfg.sanity.agent_alerts_enabled {
                    rt.status.state = eval.state;
                    rt.status.bubble_text = Some(bubble);
                    rt.status.play_chime = cfg.sanity.sound_enabled && eval.chime_kind.is_some();
                    rt.status.chime_kind = eval.chime_kind;
                    emit_status(&app_hook, &rt.status);
                }
            };
        }
    });

    // 3. Core Sanity Ticker (10s cadence)
    let app_sanity = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(10));
        loop {
            interval.tick().await;
            let Some(state) = app_sanity.try_state::<AppState>() else {
                continue;
            };
            let cfg = state.config.read().map(|c| c.clone()).unwrap_or_default();
            let manifest = active_manifest(&state.data_dir, &cfg.active_pet_id);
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
                rt.status.coding_streak_secs = rt.sanity.coding_streak_secs;
                rt.status.dnd_active = dnd;

                if let Some(n) = nudge {
                    rt.status.state = PetState::Talk;
                    rt.status.bubble_text = Some(n.message);
                    rt.status.play_chime = cfg.sanity.sound_enabled;
                    rt.status.chime_kind = Some("break".into());
                    emit_status(&app_sanity, &rt.status);
                }
            };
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

            // Register default global shortcut (non-fatal if already bound on OS)
            let _ = handle
                .global_shortcut()
                .register(initial_config.hotkey.as_str());

            // Setup System Tray
            let _ = setup_tray(&handle);

            // Start Local HTTP Webhook Server (127.0.0.1:47890)
            let wh_state = WebhookServerState {
                tx: hook_tx.clone(),
                auth_token: webhook_token.clone(),
            };
            tauri::async_runtime::spawn(async move {
                webhook::spawn_webhook_server(webhook_port, wh_state);
            });

            // Position overlay cleanly near bottom-right of primary monitor on startup
            if let Some(overlay) = handle.get_webview_window("overlay") {
                if let Ok(Some(monitor)) = overlay.current_monitor() {
                    let size = monitor.size();
                    let x = (size.width as i32 - 360).max(40);
                    let y = (size.height as i32 - 390).max(40);
                    let _ = overlay.set_position(tauri::Position::Physical(
                        tauri::PhysicalPosition::new(x, y),
                    ));
                }
            }

            // Hide Control Hub on window close (stays in system tray); on returning launches start silently in tray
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

            spawn_background_loops(handle, win_rx, hook_rx);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_app_config,
            get_runtime_status,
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running VibePet");
}
