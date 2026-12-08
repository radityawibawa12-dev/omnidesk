use std::sync::atomic::Ordering;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::state::AppState;

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open OmniDesk", true, Some("Alt+Space"))?;
    let pause_clipboard = MenuItem::with_id(
        app,
        "pause_clipboard",
        "Pause / resume clipboard",
        true,
        None::<&str>,
    )?;
    let pause_tracker = MenuItem::with_id(
        app,
        "pause_tracker",
        "Pause / resume activity tracker",
        true,
        None::<&str>,
    )?;
    let sync = MenuItem::with_id(app, "sync", "Sync now", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit OmniDesk", true, None::<&str>)?;

    let sep_one = PredefinedMenuItem::separator(app)?;
    let sep_two = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[
            &open,
            &sep_one,
            &pause_clipboard,
            &pause_tracker,
            &sync,
            &sep_two,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("omnidesk-tray")
        .tooltip("OmniDesk — Alt+Space")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_launcher(app),
            "pause_clipboard" => {
                let state = app.state::<AppState>();
                let next = !state.clip_paused.load(Ordering::Relaxed);
                state.clip_paused.store(next, Ordering::Relaxed);
                let _ = app.emit("clipboard://paused", next);
            }
            "pause_tracker" => {
                let state = app.state::<AppState>();
                let next = !state.tracker_paused.load(Ordering::Relaxed);
                state.tracker_paused.store(next, Ordering::Relaxed);
                let _ = app.emit("tracker://paused", next);
            }
            "sync" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<AppState>().inner().clone();
                    let _ = crate::supabase_client::sync_once(&app, &state).await;
                    let _ = app.emit("app://toast", "Sync finished");
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_launcher(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

pub fn show_launcher(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("launcher://opened", ());
    }
}

pub fn hide_launcher(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

pub fn toggle_launcher(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let focused = window.is_focused().unwrap_or(false);
        if visible && focused {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.set_focus();
            let _ = app.emit("launcher://opened", ());
        }
    }
}

/// Registers Alt+Space (or a user override). `unregister_all` keeps the
/// re-registration path used by Settings idempotent.
pub fn register_hotkey(app: &AppHandle, hotkey: &str) -> std::result::Result<(), String> {
    let hotkey = hotkey.trim();
    if hotkey.is_empty() {
        return Err("Hotkey cannot be empty".into());
    }

    let manager = app.global_shortcut();
    manager.unregister_all().map_err(|e| e.to_string())?;

    manager
        .on_shortcut(hotkey, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                toggle_launcher(app);
            }
        })
        .map_err(|e| format!("Could not register {hotkey}: {e}"))?;

    Ok(())
}
