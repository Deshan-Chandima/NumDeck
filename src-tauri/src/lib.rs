pub mod hook;

use hook::{DeckTriggerMode, HookEvent, HookManager, HookStatus};
use tauri::{Emitter, Manager, State};

#[tauri::command]
fn get_hook_status(hook: State<'_, HookManager>) -> HookStatus {
    hook.status()
}

#[tauri::command]
fn set_trigger_mode(
    app: tauri::AppHandle,
    hook: State<'_, HookManager>,
    mode: DeckTriggerMode,
) -> HookStatus {
    let status = hook.set_trigger_mode(mode);
    let _ = app.emit("numdeck://hook-status", status);
    status
}

#[tauri::command]
fn toggle_deck_mode(app: tauri::AppHandle, hook: State<'_, HookManager>) -> HookStatus {
    let status = hook.toggle_deck_mode();
    let _ = app.emit("numdeck://hook-status", status);
    status
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let app_handle = app.handle().clone();
            let hook_manager = HookManager::start(move |event| match event {
                HookEvent::KeyPressed(payload) => {
                    let _ = app_handle.emit("numdeck://key-intercepted", payload);
                }
                HookEvent::NumLockToggled => {
                    if let Some(mgr) = app_handle.try_state::<HookManager>() {
                        let _ = app_handle.emit("numdeck://hook-status", mgr.status());
                    }
                }
            })?;

            app.manage(hook_manager);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_hook_status,
            set_trigger_mode,
            toggle_deck_mode
        ])
        .run(tauri::generate_context!())
        .expect("error while running NumDeck");
}
