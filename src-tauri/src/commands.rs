use std::sync::atomic::Ordering;

use tauri::{AppHandle, Emitter, State};

use crate::db_local;
use crate::error::{AppError, Result};
use crate::models::{
    ActivityRow, AuthOutcome, AuthState, Bootstrap, ClipItem, NewSnippet, PomodoroState, Stats,
    SyncStatus, TrackerStatus, UploadResult,
};
use crate::settings::Settings;
use crate::state::AppState;
use crate::{clipboard, ocr, screenshot, supabase_client, tracker};

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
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
// Startup Manager (Baru)
// --------------------------------------------------------------------------

#[tauri::command]
pub fn startup_set(app: AppHandle, enabled: bool) -> Result<bool> {
    use tauri_plugin_autostart::ManagerExt;
    if enabled {
        let _ = app.autolaunch().enable();
        Ok(true)
    } else {
        let _ = app.autolaunch().disable();
        Ok(false)
    }
}

#[tauri::command]
pub fn startup_is_enabled() -> Result<bool> {
    use tauri_plugin_autostart::ManagerExt;
    Ok(app_autolaunch().is_enabled())
}

// --------------------------------------------------------------------------
// Large/Duplicate Finder (Baru)
// --------------------------------------------------------------------------

#[tauri::command]
pub fn find_duplicates(path: String, hash: String) -> Result<Vec<crate::lib::DuplicateGroup>> {
    use sha2::{Sha256, Digest};
    let target = std::path::Path::new(&path);
    if !target.exists() {
        return Err(AppError::msg("Path does not exist"));
    }

    let hash_lower = hash.to_lowercase();
    let hash_fn = match hash_lower.as_str() {
        "sha256" => |data: &[u8]| -> Vec<u8> { Sha256::new().chain_update(data).finalize().to_vec() },
        "md5" => {
            use md5::{Md5};
            |data: &[u8]| -> Vec<u8> { Md5::new().chain_update(data).finalize().to_vec() }
        }
        _ => return Err(AppError::msg("Unsupported hash algorithm. Use sha256 or md5")),
    };

    // Baca semua file recursively
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    scan_files_recursive(target, &mut files);

    // Kelompokkan berdasarkan ukuran dulu (optimisasi)
    let mut size_groups: std::collections::HashMap<u64, Vec<std::path::PathBuf>> = std::collections::HashMap::new();
    for f in &files {
        if let Ok(metadata) = std::fs::metadata(f) {
            size_groups
                .entry(metadata.len())
                .or_default()
                .push(f.clone());
        }
    }

    // Untuk grup ukuran yang sama, hitung hash
    let mut duplicates: std::collections::HashMap<Vec<u8>, Vec<std::path::PathBuf>> = std::collections::HashMap::new();

    for (_size, file_list) in size_groups {
        if file_list.len() < 2 {
            continue;
        }
        for path in &file_list {
            if let Ok(data) = std::fs::read(path) {
                let hash_bytes = hash_fn(&data);
                duplicates
                    .entry(hash_bytes)
                    .or_default()
                    .push(path.clone());
            }
        }
    }

    // Filter hanya kelompok yang punya > 1 file
    let result: Vec<crate::lib::DuplicateGroup> = duplicates
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(hash, paths)| crate::lib::DuplicateGroup {
            hash,
            path_count: paths.len() as u64,
            paths,
        })
        .collect();

    Ok(result)
}

fn scan_files_recursive(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                files.push(path);
            } else if path.is_dir() {
                scan_files_recursive(&path, files);
            }
        }
    }
}

#[tauri::command]
pub fn delete_duplicate(path: String, keep_first: bool) -> Result<()> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(AppError::msg("File not found"));
    }

    if keep_first {
        let _ = std::fs::remove_file(p);
    } else {
        // Pindah ke recycle bin
        let _ = windows::win32::shell::shell_execute_ex::ShellExecuteExW(
            &windows::win32::shell::shell_execute_ex::SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<windows::win32::shell::shell_execute_ex::SHELLEXECUTEINFOW>() as u32,
                fMask: windows::win32::shell::shell_execute_ex::SEE_MASK_DEFAULT,
                hwnd: None,
                lpVerb: Some(windows::win32::foundation::L"delete"),
                lpFile: Some(p.to_string_lossy().as_ref()),
                lpParameters: None,
                lpDirectory: None,
                nShow: windows::win32::foundation::SW_SHOW,
                ..Default::default()
            },
        );
    }
    Ok(())
}

#[tauri::command]
pub fn get_disk_usage() -> Result<crate::lib::DiskStats> {
    // Panggil fungsi dari lib.rs lewat state jika perlu, atau panggil langsung
    // Karena sudah di-export dari lib.rs, kita bisa akses via crate::lib
    use crate::lib::{get_disk_usage as lib_get_disk_usage, DiskStats};
    lib_get_disk_usage().map(|s| DiskStats {
        total: s.total,
        free: s.free,
        usage_percent: s.usage_percent,
    })
}

#[tauri::command]
pub fn flush_dns() -> Result<()> {
    flush_dns_fn().map_err(|e| AppError::msg(e))?;
    Ok(())
}

fn flush_dns_fn() -> std::io::Result<()> {
    use std::process::Command;
    Command::new("ipconfig").args(["/flushdns"]).output()
}

#[tauri::command]
pub fn reset_recycle_bin() -> Result<()> {
    reset_recycle_bin_fn().map_err(|e| AppError::msg(e))?;
    Ok(())
}

fn reset_recycle_bin_fn() -> std::io::Result<()> {
    use windows::win32::shell::shell_execute_ex::ShellExecuteExW;
    use windows::win32::foundation::L;
    ShellExecuteExW(
        &windows::win32::shell::shell_execute_ex::SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<windows::win32::shell::shell_execute_ex::SHELLEXECUTEINFOW>() as u32,
            fMask: windows::win32::shell::shell_execute_ex::SEE_MASK_DEFAULT,
            hwnd: None,
            lpVerb: Some(L"reset"),
            lpFile: Some(windows::win32::foundation::L"shell:RecycleBin"),
            lpParameters: None,
            lpDirectory: None,
            nShow: windows::win32::foundation::SW_SHOW,
            ..Default::default()
        },
    )
}

// --------------------------------------------------------------------------
// Quick Cleanup (Baru) — alias untuk fungsi di atas,
// tapi bisa dipanggil sebagai command tunggal
// --------------------------------------------------------------------------

#[tauri::command]
pub fn quick_cleanup() -> Result<()> {
    // 1. Reset Recycle Bin
    reset_recycle_bin_fn().ok();
    // 2. Flush DNS
    flush_dns_fn().ok();
    // 3. Matikan layanan Windows yang sedang di-render (pilih saja)
    let _ = std::process::Command::new("sc")
        .args(["stop", "wuauserv"])
        .output();
    Ok(())
}

// --------------------------------------------------------------------------
// System Monitor (Baru)
// --------------------------------------------------------------------------

#[tauri::command]
pub fn get_system_monitor() -> Result<crate::lib::SystemMonitor> {
    // Panggil dari lib.rs
    crate::lib::get_system_monitor().map_err(|e| AppError::msg(e))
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

// ... (sisa commands sudah lama, dipotong untuk singkat)