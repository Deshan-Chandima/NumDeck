use crate::audio::AudioEngine;
use crate::config::ConfigStore;
use crate::hook::HookManager;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_notification::NotificationExt;

/// Set to `true` only when the user explicitly clicks "Quit" from the system tray.
/// While `false`, closing the main window destroys the WebView2 instance to free RAM
/// while keeping the Rust hook, audio engine, and tray alive.
pub static ALLOW_APP_EXIT: AtomicBool = AtomicBool::new(false);

pub fn open_or_recreate_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }

    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("NumDeck")
        .inner_size(1020.0, 680.0)
        .min_inner_size(860.0, 580.0)
        .resizable(true)
        .center();

    if let Err(err) = builder.build() {
        eprintln!("NumDeck: failed to recreate main window: {err}");
    }
}

pub fn notify_if_enabled(app: &AppHandle, body: &str) {
    let enabled = app
        .try_state::<ConfigStore>()
        .map(|s| s.snapshot().settings.notifications_enabled)
        .unwrap_or(true);

    if !enabled {
        return;
    }

    // Dispatch Windows WinRT toast on a detached thread so it can NEVER
    // block or stall the keyboard event dispatcher.
    let app_clone = app.clone();
    let body_owned = body.to_string();
    std::thread::spawn(move || {
        let _ = app_clone
            .notification()
            .builder()
            .title("NumDeck")
            .body(&body_owned)
            .show();
    });
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "open_settings", "Open Settings", true, None::<&str>)?;
    let toggle_item =
        MenuItem::with_id(app, "toggle_deck_mode", "Toggle Deck Mode", true, None::<&str>)?;
    let stop_item =
        MenuItem::with_id(app, "stop_all_sounds", "Stop All Sounds", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit NumDeck", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&open_item, &toggle_item, &stop_item, &separator, &quit_item],
    )?;

    let mut tray_builder = TrayIconBuilder::with_id("numdeck-tray")
        .tooltip("NumDeck — Virtual Stream Deck & Soundboard")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open_settings" => {
                open_or_recreate_main_window(app);
            }
            "toggle_deck_mode" => {
                if let Some(hook) = app.try_state::<HookManager>() {
                    let status = hook.toggle_deck_mode();
                    let _ = app.emit("numdeck://hook-status", status);
                    let msg = if status.deck_mode_enabled {
                        "Deck Mode enabled"
                    } else {
                        "Deck Mode paused (Passthrough)"
                    };
                    notify_if_enabled(app, msg);
                }
            }
            "stop_all_sounds" => {
                if let Some(audio) = app.try_state::<AudioEngine>() {
                    audio.stop_all();
                }
            }
            "quit" => {
                ALLOW_APP_EXIT.store(true, Ordering::SeqCst);
                if let Some(audio) = app.try_state::<AudioEngine>() {
                    audio.stop_all();
                }
                if let Some(hook) = app.try_state::<HookManager>() {
                    hook.stop();
                }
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
                open_or_recreate_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    }

    tray_builder.build(app)?;
    Ok(())
}
