pub mod actions;
pub mod audio;
pub mod config;
pub mod hook;
pub mod tray;

use actions::InstalledAppInfo;
use audio::{AudioDeviceInfo, AudioEngine};
use config::{ActionConfig, AppConfig, AppSettings, ButtonConfig, ConfigStore};
use hook::{DeckTriggerMode, HookEvent, HookManager, HookStatus, KeyInterceptAction, NumpadKey};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{Emitter, Manager, RunEvent, State};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

#[derive(Debug, Clone, Serialize)]
struct PageChangedPayload {
    index: usize,
    name: String,
}

#[derive(Debug, Clone, Serialize)]
struct ActionFeedbackPayload {
    key: NumpadKey,
    label: String,
    ok: bool,
    message: String,
}

#[tauri::command]
fn get_hook_status(hook: State<'_, HookManager>) -> HookStatus {
    hook.sync_numlock()
}

#[tauri::command]
fn set_trigger_mode(
    app: tauri::AppHandle,
    hook: State<'_, HookManager>,
    config: State<'_, ConfigStore>,
    mode: DeckTriggerMode,
) -> Result<HookStatus, String> {
    let mut settings = config.snapshot().settings;
    settings.trigger_mode = mode;
    let updated_cfg = config.update_settings(settings)?;
    let status = hook.set_trigger_mode(mode);
    let _ = app.emit("numdeck://config-updated", &updated_cfg);
    let _ = app.emit("numdeck://hook-status", status);
    Ok(status)
}

#[tauri::command]
fn toggle_deck_mode(app: tauri::AppHandle, hook: State<'_, HookManager>) -> HookStatus {
    let status = hook.toggle_deck_mode();
    let _ = app.emit("numdeck://hook-status", status);
    let msg = if status.deck_mode_enabled {
        "Deck Mode enabled"
    } else {
        "Deck Mode paused (Passthrough)"
    };
    tray::notify_if_enabled(&app, msg);
    status
}

#[tauri::command]
fn get_config(app: tauri::AppHandle, config: State<'_, ConfigStore>) -> AppConfig {
    let mut cfg = config.snapshot();
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        cfg.settings.autostart = enabled;
    }
    cfg
}

#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    hook: State<'_, HookManager>,
    config: State<'_, ConfigStore>,
    settings: AppSettings,
) -> Result<AppConfig, String> {
    let autolaunch = app.autolaunch();
    if settings.autostart {
        autolaunch
            .enable()
            .map_err(|e| format!("Failed to enable autostart: {e}"))?;
    } else if autolaunch.is_enabled().unwrap_or(false) {
        autolaunch
            .disable()
            .map_err(|e| format!("Failed to disable autostart: {e}"))?;
    }

    let trigger_mode = settings.trigger_mode;
    let updated = config.update_settings(settings)?;
    let status = hook.set_trigger_mode(trigger_mode);
    let _ = app.emit("numdeck://config-updated", &updated);
    let _ = app.emit("numdeck://hook-status", status);
    Ok(updated)
}

#[tauri::command]
fn set_active_page(
    app: tauri::AppHandle,
    config: State<'_, ConfigStore>,
    index: usize,
) -> Result<AppConfig, String> {
    let updated = config.set_active_page(index)?;
    let _ = app.emit("numdeck://config-updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn add_page(
    app: tauri::AppHandle,
    config: State<'_, ConfigStore>,
    name: String,
) -> Result<AppConfig, String> {
    let updated = config.add_page(name)?;
    let _ = app.emit("numdeck://config-updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn rename_page(
    app: tauri::AppHandle,
    config: State<'_, ConfigStore>,
    page_id: String,
    name: String,
) -> Result<AppConfig, String> {
    let updated = config.rename_page(&page_id, name)?;
    let _ = app.emit("numdeck://config-updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn delete_page(
    app: tauri::AppHandle,
    config: State<'_, ConfigStore>,
    page_id: String,
) -> Result<AppConfig, String> {
    let updated = config.delete_page(&page_id)?;
    let _ = app.emit("numdeck://config-updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn reorder_pages(
    app: tauri::AppHandle,
    config: State<'_, ConfigStore>,
    ordered_ids: Vec<String>,
) -> Result<AppConfig, String> {
    let updated = config.reorder_pages(ordered_ids)?;
    let _ = app.emit("numdeck://config-updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn upsert_button(
    app: tauri::AppHandle,
    config: State<'_, ConfigStore>,
    page_id: String,
    button: ButtonConfig,
) -> Result<AppConfig, String> {
    let updated = config.upsert_button(&page_id, button)?;
    let _ = app.emit("numdeck://config-updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn clear_button(
    app: tauri::AppHandle,
    config: State<'_, ConfigStore>,
    page_id: String,
    key: NumpadKey,
) -> Result<AppConfig, String> {
    let updated = config.clear_button(&page_id, key)?;
    let _ = app.emit("numdeck://config-updated", &updated);
    Ok(updated)
}

#[tauri::command]
fn list_audio_devices() -> Vec<AudioDeviceInfo> {
    AudioEngine::list_output_devices()
}

#[tauri::command]
fn list_installed_apps() -> Vec<InstalledAppInfo> {
    actions::list_installed_apps()
}

#[tauri::command]
fn stop_all_sounds(audio: State<'_, AudioEngine>) {
    audio.stop_all();
}

#[tauri::command]
fn test_action(
    config: State<'_, ConfigStore>,
    audio: State<'_, AudioEngine>,
    action: ActionConfig,
) -> Result<(), String> {
    let (primary, secondary) = config.audio_devices();
    actions::execute_action(&action, audio.inner(), primary, secondary)
}

#[cfg(windows)]
fn acquire_single_instance_guard() -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    unsafe {
        let handle = CreateMutexW(None, false, w!("Local\\NumDeck_SingleInstance_Mutex")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = windows::Win32::Foundation::CloseHandle(handle);
            return None;
        }
        Some(handle)
    }
}

/// Clears IDE/Electron environment variables (especially `ELECTRON_RUN_AS_NODE`)
/// before any worker threads start so launched Electron apps (FACEIT, Discord,
/// VS Code, Antigravity IDE, Spotify, etc.) open as GUI apps instead of exiting
/// immediately as headless Node.js processes.
fn sanitize_process_environment() {
    const POISON_VARS: &[&str] = &[
        "ELECTRON_RUN_AS_NODE",
        "ELECTRON_NO_ATTACH_CONSOLE",
        "NODE_OPTIONS",
        "VSCODE_IPC_HOOK",
        "VSCODE_PID",
        "VSCODE_CWD",
        "VSCODE_ESM_ENTRYPOINT",
        "VSCODE_CRASH_REPORTER_PROCESS_TYPE",
        "VSCODE_CODE_CACHE_PATH",
        "VSCODE_NLS_CONFIG",
        "VSCODE_HANDLES_UNCAUGHT_ERRORS",
    ];
    for key in POISON_VARS {
        std::env::remove_var(key);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    sanitize_process_environment();

    #[cfg(windows)]
    let _instance_guard = match acquire_single_instance_guard() {
        Some(h) => h,
        None => {
            eprintln!("NumDeck is already running in the background.");
            return;
        }
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            // If launched at Windows startup with `--minimized`, destroy the initial
            // WebView2 window immediately so NumDeck starts directly in the System Tray
            // with minimal (<15 MB) RAM footprint.
            if std::env::args().any(|arg| arg == "--minimized") {
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.destroy();
                }
            }

            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app_data_dir: {e}"))?;

            let config_store = ConfigStore::load_or_init(app_data_dir)?;
            let initial_trigger = config_store.snapshot().settings.trigger_mode;
            let audio_engine = AudioEngine::new();

            app.manage(config_store);
            app.manage(audio_engine);

            tray::setup_tray(app.handle())?;

            let app_handle = app.handle().clone();
            let hook_manager = HookManager::start(move |event| match event {
                HookEvent::KeyPressed(payload) => {
                    let _ = app_handle.emit("numdeck://key-intercepted", payload);

                    match payload.action {
                        KeyInterceptAction::NextPage => {
                            if let Some(store) = app_handle.try_state::<ConfigStore>() {
                                if let Ok((index, name, cfg)) = store.cycle_page(1) {
                                    let _ = app_handle.emit("numdeck://config-updated", &cfg);
                                    let _ = app_handle.emit(
                                        "numdeck://page-changed",
                                        PageChangedPayload {
                                            index,
                                            name: name.clone(),
                                        },
                                    );
                                    tray::notify_if_enabled(
                                        &app_handle,
                                        &format!("Page switched: {name}"),
                                    );
                                }
                            }
                        }
                        KeyInterceptAction::PrevPage => {
                            if let Some(store) = app_handle.try_state::<ConfigStore>() {
                                if let Ok((index, name, cfg)) = store.cycle_page(-1) {
                                    let _ = app_handle.emit("numdeck://config-updated", &cfg);
                                    let _ = app_handle.emit(
                                        "numdeck://page-changed",
                                        PageChangedPayload {
                                            index,
                                            name: name.clone(),
                                        },
                                    );
                                    tray::notify_if_enabled(
                                        &app_handle,
                                        &format!("Page switched: {name}"),
                                    );
                                }
                            }
                        }
                        KeyInterceptAction::Trigger => {
                            if let (Some(store), Some(audio)) = (
                                app_handle.try_state::<ConfigStore>(),
                                app_handle.try_state::<AudioEngine>(),
                            ) {
                                if let Some(button) = store.active_button(payload.key) {
                                    let (primary, secondary) = store.audio_devices();
                                    let feedback_app = app_handle.clone();
                                    let btn_label = button.label.clone();
                                    let btn_key = payload.key;
                                    actions::execute_action_async(
                                        button.action,
                                        audio.inner().clone(),
                                        primary,
                                        secondary,
                                        move |res| {
                                            let (ok, message) = match res {
                                                Ok(()) => (true, format!("Triggered {btn_label}")),
                                                Err(err) => (false, err),
                                            };
                                            let _ = feedback_app.emit(
                                                "numdeck://action-feedback",
                                                ActionFeedbackPayload {
                                                    key: btn_key,
                                                    label: btn_label,
                                                    ok,
                                                    message,
                                                },
                                            );
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
                HookEvent::NumLockToggled => {
                    // Wait 25ms on a detached thread so Windows finishes toggling the
                    // hardware LED, then read the true kernel NumLock state and emit.
                    let app_clone = app_handle.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(25));
                        if let Some(mgr) = app_clone.try_state::<HookManager>() {
                            let status = mgr.sync_numlock();
                            let _ = app_clone.emit("numdeck://hook-status", status);
                            let msg = if status.is_deck_active {
                                "Deck Mode ACTIVE"
                            } else {
                                "Deck Mode INACTIVE (Normal Numpad)"
                            };
                            tray::notify_if_enabled(&app_clone, msg);
                        }
                    });
                }
            })?;

            hook_manager.set_trigger_mode(initial_trigger);
            app.manage(hook_manager);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_hook_status,
            set_trigger_mode,
            toggle_deck_mode,
            get_config,
            save_settings,
            set_active_page,
            add_page,
            rename_page,
            delete_page,
            reorder_pages,
            upsert_button,
            clear_button,
            list_audio_devices,
            list_installed_apps,
            stop_all_sounds,
            test_action
        ])
        .build(tauri::generate_context!())
        .expect("error while building NumDeck");

    // Keep the Rust background hook, audio engine, and system tray alive when the
    // main WebView2 window is closed (destroying the WebView releases its RAM).
    app.run(|_app_handle, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            if !tray::ALLOW_APP_EXIT.load(Ordering::SeqCst) {
                api.prevent_exit();
            }
        }
    });
}
