use std::sync::atomic::Ordering;

use tauri::{AppHandle, Emitter, State};

use crate::db_local;
use crate::error::{AppError, Result};
use crate::models::{
    ActivityRow, AuthOutcome, AuthState, Bootstrap, ClipItem, NewSnippet, PomodoroState, Snippet,
    Stats, SyncStatus, TrackerStatus, UploadResult,
};
use crate::settings::Settings;
use crate::state::AppState;
use crate::{clipboard, ocr, screenshot, supabase_client, tracker};

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}

#[tauri::command]
pub async fn bootstrap(state: State<'_, AppState>) -> Result<Bootstrap> {
    let settings = state.settings.read().await.clone();
    let auth = supabase_client::auth_state(state.inner()).await;
    let stats = Stats {
        clips: db_local::count_clips(&state.pool).await?,
        snippets: db_local::count_snippets(&state.pool).await?,
        pending: db_local::pending_count(&state.pool).await?,
    };
    let sync = state.sync.read().await.clone();
    let tracker_status = tracker::status(state.inner()).await;

    Ok(Bootstrap {
        settings,
        auth,
        stats,
        sync,
        tracker: tracker_status,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

// --------------------------------------------------------------------------
// Clipboard
// --------------------------------------------------------------------------

#[tauri::command]
pub async fn clipboard_list(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<ClipItem>> {
    clipboard::list(state.inner(), search.as_deref().unwrap_or("")).await
}

#[tauri::command]
pub async fn clipboard_copy_item(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    let item = db_local::clip_by_id(&state.pool, &id)
        .await?
        .ok_or_else(|| AppError::msg("Clipboard item not found"))?;
    clipboard::copy_item(&item)?;
    let _ = app.emit("app://toast", "Copied to clipboard");
    Ok(())
}

#[tauri::command]
pub async fn clipboard_copy_text(app: AppHandle, text: String) -> Result<()> {
    supabase_client::copy_to_clipboard(&text)?;
    let _ = app.emit("app://toast", "Copied to clipboard");
    Ok(())
}

#[tauri::command]
pub async fn clipboard_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    db_local::delete_clip(&state.pool, &id).await?;
    let _ = app.emit("clipboard://changed", ());
    Ok(())
}

#[tauri::command]
pub async fn clipboard_pin(state: State<'_, AppState>, id: String) -> Result<bool> {
    db_local::toggle_clip_pin(&state.pool, &id).await
}

#[tauri::command]
pub async fn clipboard_clear(
    app: AppHandle,
    state: State<'_, AppState>,
    keep_pinned: bool,
) -> Result<()> {
    db_local::clear_clips(&state.pool, keep_pinned).await?;
    let _ = app.emit("clipboard://changed", ());
    Ok(())
}

#[tauri::command]
pub async fn clipboard_set_paused(state: State<'_, AppState>, paused: bool) -> Result<bool> {
    state.clip_paused.store(paused, Ordering::Relaxed);
    Ok(paused)
}

// --------------------------------------------------------------------------
// Snippets
// --------------------------------------------------------------------------

#[tauri::command]
pub async fn snippet_list(state: State<'_, AppState>, search: Option<String>) -> Result<Vec<Snippet>> {
    db_local::list_snippets(&state.pool, search.as_deref().unwrap_or("")).await
}

#[tauri::command]
pub async fn snippet_create(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewSnippet,
) -> Result<Snippet> {
    if input.content.trim().is_empty() {
        return Err(AppError::msg("Snippet content cannot be empty."));
    }

    let timestamp = now_iso();
    let snippet = Snippet {
        id: uuid::Uuid::new_v4().to_string(),
        title: if input.title.trim().is_empty() {
            input
                .content
                .lines()
                .next()
                .unwrap_or("Untitled")
                .chars()
                .take(60)
                .collect()
        } else {
            input.title.trim().to_string()
        },
        content: input.content,
        category: if input.category.trim().is_empty() {
            "general".into()
        } else {
            input.category.trim().to_lowercase()
        },
        is_pinned: input.is_pinned,
        created_at: timestamp.clone(),
        updated_at: timestamp,
        dirty: true,
    };

    db_local::insert_snippet(&state.pool, &snippet).await?;
    let _ = app.emit("snippets://changed", ());
    Ok(snippet)
}

#[tauri::command]
pub async fn snippet_update(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    input: NewSnippet,
) -> Result<Snippet> {
    let existing = db_local::snippet_by_id(&state.pool, &id)
        .await?
        .ok_or_else(|| AppError::msg("Snippet not found"))?;

    let snippet = Snippet {
        id: existing.id,
        title: input.title.trim().to_string(),
        content: input.content,
        category: if input.category.trim().is_empty() {
            "general".into()
        } else {
            input.category.trim().to_lowercase()
        },
        is_pinned: input.is_pinned,
        created_at: existing.created_at,
        updated_at: now_iso(),
        dirty: true,
    };

    db_local::insert_snippet(&state.pool, &snippet).await?;
    let _ = app.emit("snippets://changed", ());
    Ok(snippet)
}

#[tauri::command]
pub async fn snippet_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    db_local::delete_snippet(&state.pool, &id).await?;
    let _ = app.emit("snippets://changed", ());
    Ok(())
}

// --------------------------------------------------------------------------
// Screen capture / uploads
// --------------------------------------------------------------------------

#[tauri::command]
pub async fn capture_screenshot(state: State<'_, AppState>) -> Result<crate::models::ScreenshotResult> {
    let paths = state.paths.clone();

    tokio::task::spawn_blocking(move || -> Result<crate::models::ScreenshotResult> {
        let capture = screenshot::capture_virtual_screen()?;
        let filename = format!(
            "omnidesk-{}.png",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        );
        let path = paths.screenshots_dir.join(filename);
        screenshot::save_png(&path, &capture)?;

        let (ocr_text, ocr_ok, ocr_error) = match ocr::recognize(&capture) {
            Ok(text) => (text, true, None),
            Err(err) => (String::new(), false, Some(err.to_string())),
        };

        Ok(crate::models::ScreenshotResult {
            path: path.to_string_lossy().to_string(),
            width: capture.width,
            height: capture.height,
            preview_data_url: screenshot::preview_data_url(&capture, 640)?,
            ocr_text,
            ocr_ok,
            ocr_error,
        })
    })
    .await
    .map_err(|e| AppError::msg(format!("capture task failed: {e}")))?
}

#[tauri::command]
pub async fn upload_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    copy_url: Option<bool>,
) -> Result<UploadResult> {
    let file_path = std::path::PathBuf::from(&path);
    if !file_path.is_file() {
        return Err(AppError::msg("That path is not a file."));
    }

    let metadata = tokio::fs::metadata(&file_path).await?;
    let bytes = tokio::fs::read(&file_path).await?;
    let filename = file_path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "upload.bin".into());
    let mime = supabase_client::mime_for(&filename);

    let result = supabase_client::upload_bytes(state.inner(), bytes, &filename, mime).await?;

    if copy_url.unwrap_or(true) {
        let _ = supabase_client::copy_to_clipboard(&result.signed_url);
    }

    let _ = app.emit(
        "app://toast",
        format!("Uploaded {:.1} KB", metadata.len() as f64 / 1024.0),
    );
    Ok(result)
}

#[tauri::command]
pub async fn reveal_path(path: String) -> Result<()> {
    use std::process::Command;

    let target = std::path::PathBuf::from(&path);
    if !target.exists() {
        return Err(AppError::msg("Path does not exist."));
    }

    let mut command = Command::new("explorer");
    if target.is_file() {
        command.arg("/select,").arg(&target);
    } else {
        command.arg(&target);
    }
    command
        .spawn()
        .map_err(|e| AppError::msg(format!("Could not open Explorer: {e}")))?;
    Ok(())
}

#[tauri::command]
pub async fn open_data_dir(state: State<'_, AppState>) -> Result<()> {
    std::process::Command::new("explorer")
        .arg(state.paths.data_dir.as_os_str())
        .spawn()
        .map_err(|e| AppError::msg(format!("Could not open Explorer: {e}")))?;
    Ok(())
}

// --------------------------------------------------------------------------
// Tracker & Pomodoro
// --------------------------------------------------------------------------

#[tauri::command]
pub async fn tracker_status(state: State<'_, AppState>) -> Result<TrackerStatus> {
    Ok(tracker::status(state.inner()).await)
}

#[tauri::command]
pub async fn tracker_set_paused(
    app: AppHandle,
    state: State<'_, AppState>,
    paused: bool,
) -> Result<bool> {
    state.tracker_paused.store(paused, Ordering::Relaxed);
    let _ = app.emit("tracker://changed", ());
    Ok(paused)
}

#[tauri::command]
pub async fn activity_today(state: State<'_, AppState>) -> Result<Vec<ActivityRow>> {
    db_local::today_activity(&state.pool, &tracker::today_string()).await
}

#[tauri::command]
pub async fn pomodoro_start(
    app: AppHandle,
    state: State<'_, AppState>,
    focus_minutes: u32,
    break_minutes: u32,
) -> Result<PomodoroState> {
    let snapshot = tracker::pomodoro_start(state.inner(), focus_minutes, break_minutes).await;
    let _ = app.emit("pomodoro://tick", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn pomodoro_toggle(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PomodoroState> {
    let snapshot = tracker::pomodoro_toggle(state.inner()).await;
    let _ = app.emit("pomodoro://tick", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn pomodoro_reset(app: AppHandle, state: State<'_, AppState>) -> Result<PomodoroState> {
    let snapshot = tracker::pomodoro_reset(state.inner()).await;
    let _ = app.emit("pomodoro://tick", &snapshot);
    Ok(snapshot)
}

// --------------------------------------------------------------------------
// Settings & auth
// --------------------------------------------------------------------------

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>) -> Result<Settings> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
pub async fn settings_save(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings> {
    let mut incoming = settings;
    incoming.supabase_url = incoming.supabase_url.trim().trim_end_matches('/').to_string();
    incoming.anon_key = incoming.anon_key.trim().to_string();
    incoming.device_name = if incoming.device_name.trim().is_empty() {
        "windows-pc".into()
    } else {
        incoming.device_name.trim().to_string()
    };
    incoming.hotkey = incoming.hotkey.trim().to_string();
    incoming.retention_days = incoming.retention_days.clamp(1, 365);
    incoming.max_upload_mb = incoming.max_upload_mb.clamp(1, 100);

    if !incoming.is_configured() {
        return Err(AppError::msg(
            "Supabase URL and anon key are required to enable cloud sync.",
        ));
    }
    if !incoming.supabase_url.starts_with("http") {
        return Err(AppError::msg("Supabase URL must start with http(s)://"));
    }

    let previous = state.settings.read().await.clone();
    let credentials_changed =
        previous.supabase_url != incoming.supabase_url || previous.anon_key != incoming.anon_key;

    if credentials_changed {
        supabase_client::sign_out(state.inner()).await?;
        incoming.email.clear();
    }

    incoming.save(&state.pool).await?;
    *state.settings.write().await = incoming.clone();

    if incoming.hotkey != previous.hotkey {
        if let Err(err) = crate::register_hotkey(&app, &incoming.hotkey) {
            log::warn!("could not re-register hotkey: {err}");
        }
    }

    if incoming.autostart != previous.autostart {
        use tauri_plugin_autostart::ManagerExt;
        if incoming.autostart {
            let _ = app.autolaunch().enable();
        } else {
            let _ = app.autolaunch().disable();
        }
    }

    let _ = app.emit("settings://changed", &incoming);
    Ok(incoming)
}

#[tauri::command]
pub async fn auth_sign_in(
    state: State<'_, AppState>,
    email: String,
    password: String,
) -> Result<AuthState> {
    supabase_client::sign_in(state.inner(), &email, &password).await?;
    Ok(supabase_client::auth_state(state.inner()).await)
}

#[tauri::command]
pub async fn auth_sign_up(
    state: State<'_, AppState>,
    email: String,
    password: String,
) -> Result<AuthOutcome> {
    let (auth, needs_confirmation) =
        supabase_client::sign_up(state.inner(), &email, &password).await?;
    Ok(AuthOutcome {
        auth,
        needs_confirmation,
    })
}

#[tauri::command]
pub async fn auth_sign_out(state: State<'_, AppState>) -> Result<AuthState> {
    supabase_client::sign_out(state.inner()).await?;
    Ok(AuthState::signed_out())
}

#[tauri::command]
pub async fn auth_state(state: State<'_, AppState>) -> Result<AuthState> {
    Ok(supabase_client::auth_state(state.inner()).await)
}

// --------------------------------------------------------------------------
// Sync & window
// --------------------------------------------------------------------------

#[tauri::command]
pub async fn sync_now(app: AppHandle, state: State<'_, AppState>) -> Result<SyncStatus> {
    supabase_client::sync_once(&app, state.inner()).await
}

#[tauri::command]
pub async fn app_hide(app: AppHandle) -> Result<()> {
    crate::hide_launcher(&app);
    Ok(())
}

#[tauri::command]
pub async fn app_show(app: AppHandle) -> Result<()> {
    crate::show_launcher(&app);
    Ok(())
}

#[tauri::command]
pub async fn set_modal_open(state: State<'_, AppState>, open: bool) -> Result<()> {
    state.modal_open.store(open, Ordering::Relaxed);
    Ok(())
}
