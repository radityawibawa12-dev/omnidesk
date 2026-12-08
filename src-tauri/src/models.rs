use serde::{Deserialize, Serialize};

/// Everything returned across the Tauri IPC boundary uses camelCase so the
/// TypeScript layer stays idiomatic.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipItem {
    pub id: String,
    pub content: String,
    pub kind: String,
    pub source_app: Option<String>,
    pub preview: Option<String>,
    pub created_at: String,
    pub pinned: bool,
    pub synced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: String,
    pub title: String,
    pub content: String,
    pub category: String,
    pub is_pinned: bool,
    pub created_at: String,
    pub updated_at: String,
    pub dirty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSnippet {
    pub title: String,
    pub content: String,
    pub category: String,
    #[serde(default)]
    pub is_pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRow {
    pub app_name: String,
    pub duration_seconds: i64,
    pub logged_date: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub online: bool,
    pub pending: i64,
    pub last_sync: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthState {
    pub authenticated: bool,
    pub email: Option<String>,
    pub user_id: Option<String>,
    pub expires_at: Option<i64>,
}

impl AuthState {
    pub fn signed_out() -> Self {
        Self {
            authenticated: false,
            email: None,
            user_id: None,
            expires_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub clips: i64,
    pub snippets: i64,
    pub pending: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthOutcome {
    pub auth: AuthState,
    pub needs_confirmation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub settings: crate::settings::Settings,
    pub auth: AuthState,
    pub stats: Stats,
    pub sync: SyncStatus,
    pub tracker: TrackerStatus,
    pub app_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotResult {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub preview_data_url: String,
    pub ocr_text: String,
    pub ocr_ok: bool,
    pub ocr_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadResult {
    pub path: String,
    pub signed_url: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroState {
    pub phase: String, // idle | focus | break
    pub remaining_secs: u32,
    pub running: bool,
    pub sessions_today: u32,
    pub focus_minutes: u32,
    pub break_minutes: u32,
    pub total_secs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackerStatus {
    pub tracking: bool,
    pub paused: bool,
    pub current_app: Option<String>,
    pub today: Vec<ActivityRow>,
    pub pomodoro: PomodoroState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackerTick {
    pub current_app: Option<String>,
    pub paused: bool,
    pub today_seconds: i64,
}
