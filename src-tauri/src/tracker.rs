use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::json;
use tauri::{AppHandle, Emitter};

use crate::db_local;
use crate::models::{PomodoroState, TrackerStatus, TrackerTick};
use crate::state::{AppState, Phase};

pub fn today_string() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

// --------------------------------------------------------------------------
// Win32 foreground window / idle probes
// --------------------------------------------------------------------------

#[cfg(windows)]
pub fn foreground_app() -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }

        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if !ok || size == 0 {
            return None;
        }

        let path = String::from_utf16_lossy(&buffer[..size as usize]);
        let exe = path.rsplit('\\').next().unwrap_or(&path);
        let name = exe.trim_end_matches(".exe");
        if name.is_empty() {
            return None;
        }
        Some(friendly_app(name))
    }
}

#[cfg(not(windows))]
pub fn foreground_app() -> Option<String> {
    None
}

fn friendly_app(name: &str) -> String {
    match name.to_ascii_lowercase().as_str() {
        "chrome" => "Google Chrome".into(),
        "msedge" => "Microsoft Edge".into(),
        "firefox" => "Firefox".into(),
        "code" => "VS Code".into(),
        "explorer" => "File Explorer".into(),
        "winword" => "Microsoft Word".into(),
        "excel" => "Microsoft Excel".into(),
        "powerpnt" => "PowerPoint".into(),
        "notepad" => "Notepad".into(),
        "windowsterminal" | "wt" => "Windows Terminal".into(),
        "spotify" => "Spotify".into(),
        "discord" => "Discord".into(),
        "slack" => "Slack".into(),
        "figma" => "Figma".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => name.to_string(),
            }
        }
    }
}

#[cfg(windows)]
pub fn idle_seconds() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut info).as_bool() {
            let now = GetTickCount();
            (now.wrapping_sub(info.dwTime) / 1000) as u64
        } else {
            0
        }
    }
}

#[cfg(not(windows))]
pub fn idle_seconds() -> u64 {
    0
}

// --------------------------------------------------------------------------
// Background tracker
// --------------------------------------------------------------------------

pub fn spawn_tracker(app: AppHandle, state: AppState) {
    tauri::async_runtime::spawn(async move {
        let mut accumulator: HashMap<String, i64> = HashMap::new();
        let mut last_flush = Instant::now();

        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;

            let settings = state.settings.read().await.clone();
            let paused = state.tracker_paused.load(Ordering::Relaxed) || !settings.tracker_enabled;

            let mut current = None;
            if !paused && idle_seconds() < 90 {
                if let Some(name) = foreground_app() {
                    if !name.eq_ignore_ascii_case("omnidesk") {
                        current = Some(name.clone());
                        *accumulator.entry(name).or_insert(0) += 5;
                    }
                }
            }

            *state.current_app.write().await = current.clone();

            if last_flush.elapsed() >= Duration::from_secs(60) {
                flush_activity(&state, &mut accumulator).await;
                last_flush = Instant::now();
            }

            let date = today_string();
            let stored = db_local::today_total(&state.pool, &date).await.unwrap_or(0);
            let pending: i64 = accumulator.values().sum();
            let _ = app.emit(
                "tracker://tick",
                TrackerTick {
                    current_app: current,
                    paused,
                    today_seconds: stored + pending,
                },
            );
        }
    });
}

async fn flush_activity(state: &AppState, accumulator: &mut HashMap<String, i64>) {
    if accumulator.is_empty() {
        return;
    }
    let date = today_string();
    for (app_name, seconds) in accumulator.drain() {
        if seconds > 0 {
            if let Err(err) = db_local::add_activity(&state.pool, &app_name, seconds, &date).await {
                log::warn!("failed to record activity for {app_name}: {err}");
            }
        }
    }
}

pub async fn status(state: &AppState) -> TrackerStatus {
    let date = today_string();
    let today = db_local::today_activity(&state.pool, &date)
        .await
        .unwrap_or_default();
    let current = state.current_app.read().await.clone();

    TrackerStatus {
        tracking: state.settings.read().await.tracker_enabled,
        paused: state.tracker_paused.load(Ordering::Relaxed),
        current_app: current,
        today,
        pomodoro: state.pomodoro.lock().await.snapshot(),
    }
}

// --------------------------------------------------------------------------
// Pomodoro (kept in Rust so it survives window hide/show and tray use)
// --------------------------------------------------------------------------

pub fn spawn_pomodoro(app: AppHandle, state: AppState) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;

            let (snapshot, completed) = {
                let mut pomodoro = state.pomodoro.lock().await;
                let mut completed: Option<&'static str> = None;

                if pomodoro.running && pomodoro.remaining_secs > 0 {
                    pomodoro.remaining_secs -= 1;

                    if pomodoro.remaining_secs == 0 {
                        match pomodoro.phase {
                            Phase::Focus => {
                                pomodoro.sessions_today += 1;
                                state
                                    .sessions_today
                                    .store(pomodoro.sessions_today, Ordering::Relaxed);
                                completed = Some("focus");
                                pomodoro.phase = Phase::Break;
                                pomodoro.total_secs = pomodoro.break_minutes * 60;
                                pomodoro.remaining_secs = pomodoro.total_secs;
                            }
                            Phase::Break => {
                                completed = Some("break");
                                pomodoro.phase = Phase::Focus;
                                pomodoro.total_secs = pomodoro.focus_minutes * 60;
                                pomodoro.remaining_secs = pomodoro.total_secs;
                            }
                            Phase::Idle => {
                                pomodoro.running = false;
                            }
                        }
                    }
                }

                (pomodoro.snapshot(), completed)
            };

            if let Some(phase) = completed {
                let count = state.sessions_today.load(Ordering::Relaxed);
                let payload = json!({ "date": today_string(), "count": count }).to_string();
                let _ = db_local::kv_set(&state.pool, "pomodoro_sessions", &payload).await;
                let _ = app.emit("pomodoro://complete", json!({ "phase": phase }));
                if phase == "focus" {
                    crate::show_launcher(&app);
                }
            }

            let _ = app.emit("pomodoro://tick", snapshot);
        }
    });
}

pub async fn load_sessions(state: &AppState) {
    let Ok(Some(raw)) = db_local::kv_get(&state.pool, "pomodoro_sessions").await else {
        return;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    let today = today_string();
    if value.get("date").and_then(|v| v.as_str()) == Some(today.as_str()) {
        let count = value.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        state.sessions_today.store(count, Ordering::Relaxed);
        state.pomodoro.lock().await.sessions_today = count;
    }
}

pub async fn pomodoro_start(state: &AppState, focus_minutes: u32, break_minutes: u32) -> PomodoroState {
    let focus = focus_minutes.clamp(1, 180);
    let brk = break_minutes.clamp(1, 60);

    let mut pomodoro = state.pomodoro.lock().await;
    pomodoro.focus_minutes = focus;
    pomodoro.break_minutes = brk;
    pomodoro.phase = Phase::Focus;
    pomodoro.running = true;
    pomodoro.total_secs = focus * 60;
    pomodoro.remaining_secs = pomodoro.total_secs;
    pomodoro.snapshot()
}

pub async fn pomodoro_toggle(state: &AppState) -> PomodoroState {
    let mut pomodoro = state.pomodoro.lock().await;

    if pomodoro.phase == Phase::Idle {
        pomodoro.phase = Phase::Focus;
        pomodoro.total_secs = pomodoro.focus_minutes * 60;
        if pomodoro.remaining_secs == 0 {
            pomodoro.remaining_secs = pomodoro.total_secs;
        }
    }

    pomodoro.running = !pomodoro.running;
    pomodoro.snapshot()
}

pub async fn pomodoro_reset(state: &AppState) -> PomodoroState {
    let mut pomodoro = state.pomodoro.lock().await;
    pomodoro.phase = Phase::Idle;
    pomodoro.running = false;
    pomodoro.total_secs = pomodoro.focus_minutes * 60;
    pomodoro.remaining_secs = pomodoro.total_secs;
    pomodoro.snapshot()
}
