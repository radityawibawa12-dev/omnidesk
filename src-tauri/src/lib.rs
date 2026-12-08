#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod commands;
mod db_local;
mod error;
mod models;
mod ocr;
mod screenshot;
mod settings;
mod state;
mod supabase_client;
mod tracker;
mod tray;

use std::sync::atomic::Ordering;

use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use crate::state::AppState;

pub use tray::{hide_launcher, register_hotkey, show_launcher};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_launcher(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None::<Vec<&str>>,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let paths = settings::AppPaths::resolve()?;
            let pool = tauri::async_runtime::block_on(db_local::init(&paths))?;
            let settings = tauri::async_runtime::block_on(settings::Settings::load(&pool))?;

            let state = AppState::new(pool, paths.clone(), settings.clone());

            match settings::load_session(&paths) {
                Ok(Some(session)) => {
                    *tauri::async_runtime::block_on(state.session.write()) = Some(session);
                }
                Ok(None) => {}
                Err(err) => log::warn!("could not restore session: {err}"),
            }

            app.manage(state.clone());
            tauri::async_runtime::block_on(tracker::load_sessions(&state));

            tray::setup(&handle)?;

            if let Err(err) = tray::register_hotkey(&handle, &settings.hotkey) {
                log::warn!("{err}");
            }

            if settings.autostart {
                use tauri_plugin_autostart::ManagerExt;
                let _ = app.autolaunch().enable();
            }

            clipboard::spawn_watcher(handle.clone(), state.clone());
            tracker::spawn_tracker(handle.clone(), state.clone());
            tracker::spawn_pomodoro(handle.clone(), state.clone());
            supabase_client::spawn_sync_worker(handle, state);

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(false) = event {
                if window.label() != "main" {
                    return;
                }
                if let Some(state) = window.try_state::<AppState>() {
                    if !state.modal_open.load(Ordering::Relaxed) {
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::clipboard_list,
            commands::clipboard_copy_item,
            commands::clipboard_copy_text,
            commands::clipboard_delete,
            commands::clipboard_pin,
            commands::clipboard_clear,
            commands::clipboard_set_paused,
            commands::snippet_list,
            commands::snippet_create,
            commands::snippet_update,
            commands::snippet_delete,
            commands::capture_screenshot,
            commands::upload_file,
            commands::reveal_path,
            commands::open_data_dir,
            commands::tracker_status,
            commands::tracker_set_paused,
            commands::activity_today,
            commands::pomodoro_start,
            commands::pomodoro_toggle,
            commands::pomodoro_reset,
            commands::settings_get,
            commands::settings_save,
            commands::auth_sign_in,
            commands::auth_sign_up,
            commands::auth_sign_out,
            commands::auth_state,
            commands::sync_now,
            commands::app_hide,
            commands::app_show,
            commands::set_modal_open,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OmniDesk");
}
