pub mod actions;
pub mod audio;
pub mod config;
pub mod hook;

use audio::{AudioDeviceInfo, AudioEngine};
use config::{ActionConfig, AppConfig, AppSettings, ButtonConfig, ConfigStore};
use hook::{DeckTriggerMode, HookEvent, HookManager, HookStatus, KeyInterceptAction, NumpadKey};
use serde::Serialize;
use tauri::{Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
struct PageChangedPayload {
    index: usize,
    name: String,
}

#[tauri::command]
fn get_hook_status(hook: State<'_, HookManager>) -> HookStatus {
    hook.status()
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
    status
}

#[tauri::command]
fn get_config(config: State<'_, ConfigStore>) -> AppConfig {
    config.snapshot()
}

#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    hook: State<'_, HookManager>,
    config: State<'_, ConfigStore>,
    settings: AppSettings,
) -> Result<AppConfig, String> {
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
    actions::execute_action_async(action, audio.inner().clone(), primary, secondary);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app_data_dir: {e}"))?;

            let config_store = ConfigStore::load_or_init(app_data_dir)?;
            let initial_trigger = config_store.snapshot().settings.trigger_mode;
            let audio_engine = AudioEngine::new();

            app.manage(config_store);
            app.manage(audio_engine);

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
                                        PageChangedPayload { index, name },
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
                                        PageChangedPayload { index, name },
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
                                    actions::execute_action_async(
                                        button.action,
                                        audio.inner().clone(),
                                        primary,
                                        secondary,
                                    );
                                }
                            }
                        }
                    }
                }
                HookEvent::NumLockToggled => {
                    if let Some(mgr) = app_handle.try_state::<HookManager>() {
                        let _ = app_handle.emit("numdeck://hook-status", mgr.status());
                    }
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
            stop_all_sounds,
            test_action
        ])
        .run(tauri::generate_context!())
        .expect("error while running NumDeck");
}
