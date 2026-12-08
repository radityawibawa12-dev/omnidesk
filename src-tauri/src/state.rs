use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::Arc;

use sqlx::SqlitePool;
use tokio::sync::{Mutex, RwLock};

use crate::models::{PomodoroState, SyncStatus};
use crate::settings::{AppPaths, Session, Settings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Focus,
    Break,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Focus => "focus",
            Phase::Break => "break",
        }
    }
}

#[derive(Debug)]
pub struct Pomodoro {
    pub phase: Phase,
    pub remaining_secs: u32,
    pub running: bool,
    pub sessions_today: u32,
    pub focus_minutes: u32,
    pub break_minutes: u32,
    pub total_secs: u32,
}

impl Default for Pomodoro {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            remaining_secs: 25 * 60,
            running: false,
            sessions_today: 0,
            focus_minutes: 25,
            break_minutes: 5,
            total_secs: 25 * 60,
        }
    }
}

impl Pomodoro {
    pub fn snapshot(&self) -> PomodoroState {
        PomodoroState {
            phase: self.phase.as_str().to_string(),
            remaining_secs: self.remaining_secs,
            running: self.running,
            sessions_today: self.sessions_today,
            focus_minutes: self.focus_minutes,
            break_minutes: self.break_minutes,
            total_secs: self.total_secs,
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub http: reqwest::Client,
    pub paths: Arc<AppPaths>,
    pub settings: Arc<RwLock<Settings>>,
    pub session: Arc<RwLock<Option<Session>>>,
    pub sync: Arc<RwLock<SyncStatus>>,
    pub pomodoro: Arc<Mutex<Pomodoro>>,
    pub current_app: Arc<RwLock<Option<String>>>,
    pub clip_paused: Arc<AtomicBool>,
    pub tracker_paused: Arc<AtomicBool>,
    pub modal_open: Arc<AtomicBool>,
    pub sessions_today: Arc<AtomicU32>,
}

impl AppState {
    pub fn new(pool: SqlitePool, paths: AppPaths, settings: Settings) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("OmniDesk/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(45))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            pool,
            http,
            paths: Arc::new(paths),
            settings: Arc::new(RwLock::new(settings)),
            session: Arc::new(RwLock::new(None)),
            sync: Arc::new(RwLock::new(SyncStatus::default())),
            pomodoro: Arc::new(Mutex::new(Pomodoro::default())),
            current_app: Arc::new(RwLock::new(None)),
            clip_paused: Arc::new(AtomicBool::new(false)),
            tracker_paused: Arc::new(AtomicBool::new(false)),
            modal_open: Arc::new(AtomicBool::new(false)),
            sessions_today: Arc::new(AtomicU32::new(0)),
        }
    }

    pub async fn device_name(&self) -> String {
        self.settings.read().await.device_name.clone()
    }
}
