use std::sync::atomic::Ordering;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::db_local::{self, NewClip};
use crate::error::{AppError, Result};
use crate::models::ClipItem;
use crate::screenshot::RawCapture;
use crate::state::AppState;

const MAX_TEXT_CHARS: usize = 200_000;

fn hash_text(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"text:");
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn hash_image(width: u32, height: u32, bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"image:");
    hasher.update(width.to_le_bytes());
    hasher.update(height.to_le_bytes());
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Poll the Windows clipboard off the UI thread, persist locally first and
/// only then let the sync worker mirror it to Supabase. `spawn_blocking` keeps
/// large (4K) image reads from stalling the async runtime.
pub fn spawn_watcher(app: AppHandle, state: AppState) {
    tauri::async_runtime::spawn(async move {
        let mut last_hash = String::new();
        let mut tick: u32 = 0;

        loop {
            tokio::time::sleep(Duration::from_millis(750)).await;
            tick = tick.wrapping_add(1);

            if state.clip_paused.load(Ordering::Relaxed) {
                continue;
            }

            let settings = state.settings.read().await.clone();
            if !settings.watch_clipboard {
                continue;
            }

            if tick % 4800 == 0 {
                let _ = db_local::prune_clips(&state.pool, settings.retention_days).await;
                continue;
            }

            let paths = state.paths.clone();
            let read = tokio::task::spawn_blocking(move || read_clipboard(&paths))
                .await
                .map_err(|e| AppError::msg(format!("clipboard task: {e}")));

            let Ok(Ok(Some(candidate))) = read else {
                continue;
            };

            if candidate.hash == last_hash {
                continue;
            }
            last_hash = candidate.hash.clone();

            let source_app = crate::tracker::foreground_app();
            let clip = NewClip {
                id: uuid::Uuid::new_v4().to_string(),
                content: candidate.content,
                kind: candidate.kind,
                source_app,
                preview: candidate.preview,
                created_at: chrono::Utc::now().to_rfc3339(),
                hash: candidate.hash,
            };

            let device = state.device_name().await;
            match db_local::insert_clip(&state.pool, &clip, &device).await {
                Ok(Some(id)) => {
                    if let Ok(Some(item)) = db_local::clip_by_id(&state.pool, &id).await {
                        let _ = app.emit("clipboard://new", &item);
                    }
                }
                Ok(None) => {}
                Err(err) => log::warn!("failed to store clipboard item: {err}"),
            }
        }
    });
}

struct Candidate {
    content: String,
    kind: String,
    preview: Option<String>,
    hash: String,
}

fn read_clipboard(paths: &crate::settings::AppPaths) -> Result<Option<Candidate>> {
    let mut clipboard = arboard::Clipboard::new()?;

    match clipboard.get_text() {
        Ok(text) if !text.trim().is_empty() => {
            let text: String = text.chars().take(MAX_TEXT_CHARS).collect();
            let hash = hash_text(&text);
            return Ok(Some(Candidate {
                content: text,
                kind: "text".into(),
                preview: None,
                hash,
            }));
        }
        _ => {}
    }

    let image = match clipboard.get_image() {
        Ok(image) => image,
        Err(_) => return Ok(None),
    };

    if image.width == 0 || image.height == 0 {
        return Ok(None);
    }

    let width = image.width as u32;
    let height = image.height as u32;
    let hash = hash_image(width, height, &image.bytes);
    let id = uuid::Uuid::new_v4().to_string();
    let path = paths.clips_dir.join(format!("{id}.png"));

    let capture = RawCapture {
        rgba: image.bytes.to_vec(),
        width,
        height,
    };
    crate::screenshot::save_png(&path, &capture)?;
    let preview = crate::screenshot::preview_data_url(&capture, 260).ok();

    Ok(Some(Candidate {
        content: path.to_string_lossy().to_string(),
        kind: "image".into(),
        preview,
        hash,
    }))
}

pub async fn list(state: &AppState, search: &str) -> Result<Vec<ClipItem>> {
    db_local::list_clips(&state.pool, search, 200).await
}

pub fn copy_item(item: &ClipItem) -> Result<()> {
    if item.kind == "image" {
        let image = crate::screenshot::png_to_arboard(std::path::Path::new(&item.content))?;
        let mut clipboard = arboard::Clipboard::new()?;
        clipboard.set_image(image)?;
    } else {
        let mut clipboard = arboard::Clipboard::new()?;
        clipboard.set_text(item.content.clone())?;
    }
    Ok(())
}
