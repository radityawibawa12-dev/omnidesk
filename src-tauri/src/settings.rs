use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{AppError, Result};

const DEFAULT_URL: &str = match option_env!("OMNIDESK_SUPABASE_URL") {
    Some(v) => v,
    None => "",
};
const DEFAULT_ANON_KEY: &str = match option_env!("OMNIDESK_SUPABASE_ANON_KEY") {
    Some(v) => v,
    None => "",
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub supabase_url: String,
    pub anon_key: String,
    pub email: String,
    pub device_name: String,
    pub watch_clipboard: bool,
    pub sync_enabled: bool,
    pub tracker_enabled: bool,
    pub autostart: bool,
    pub hotkey: String,
    pub retention_days: u32,
    pub max_upload_mb: u32,
}

impl Default for Settings {
    fn default() -> Self {
        let hostname = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "windows-pc".into());
        Self {
            supabase_url: DEFAULT_URL.trim_end_matches('/').to_string(),
            anon_key: DEFAULT_ANON_KEY.to_string(),
            email: String::new(),
            device_name: hostname,
            watch_clipboard: true,
            sync_enabled: true,
            tracker_enabled: true,
            autostart: false,
            hotkey: "Alt+Space".into(),
            retention_days: 30,
            max_upload_mb: 20,
        }
    }
}

impl Settings {
    pub fn is_configured(&self) -> bool {
        !self.supabase_url.trim().is_empty() && !self.anon_key.trim().is_empty()
    }

    pub async fn load(pool: &SqlitePool) -> Result<Self> {
        let mut settings = Self::default();

        if let Some(raw) = crate::db_local::kv_get(pool, "settings").await? {
            match serde_json::from_str::<Settings>(&raw) {
                Ok(stored) => {
                    settings = stored;
                    // Keep compiled-in defaults when older builds stored blanks.
                    if settings.supabase_url.trim().is_empty() {
                        settings.supabase_url = DEFAULT_URL.trim_end_matches('/').to_string();
                    }
                    if settings.anon_key.trim().is_empty() {
                        settings.anon_key = DEFAULT_ANON_KEY.to_string();
                    }
                    if settings.device_name.trim().is_empty() {
                        settings.device_name = Self::default().device_name;
                    }
                    if settings.hotkey.trim().is_empty() {
                        settings.hotkey = "Alt+Space".into();
                    }
                }
                Err(err) => log::warn!("invalid stored settings, using defaults: {err}"),
            }
        }

        Ok(settings)
    }

    pub async fn save(&self, pool: &SqlitePool) -> Result<()> {
        let raw = serde_json::to_string(self)?;
        crate::db_local::kv_set(pool, "settings", &raw).await
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    pub user_id: String,
    pub email: String,
}

impl Session {
    pub fn is_expiring(&self) -> bool {
        let now = chrono::Utc::now().timestamp();
        self.expires_at - now < 90
    }
}

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub clips_dir: PathBuf,
    pub screenshots_dir: PathBuf,
    pub db_path: PathBuf,
    pub session_path: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Result<Self> {
        let base = dirs::data_dir()
            .ok_or_else(|| AppError::msg("could not resolve %APPDATA%"))?
            .join("OmniDesk");

        let clips_dir = base.join("clips");
        let screenshots_dir = base.join("screenshots");

        for dir in [&base, &clips_dir, &screenshots_dir] {
            std::fs::create_dir_all(dir)?;
        }

        Ok(Self {
            db_path: base.join("omnidesk.db"),
            session_path: base.join("session.bin"),
            data_dir: base,
            clips_dir,
            screenshots_dir,
        })
    }
}

// ---------------------------------------------------------------------------
// Session at rest: DPAPI (current Windows user) so a stolen file is useless.
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod dpapi {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    use crate::error::{AppError, Result};

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        }
    }

    unsafe fn take(out: &CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let slice = std::slice::from_raw_parts(out.pbData, out.cbData as usize);
        let owned = slice.to_vec();
        let _ = LocalFree(HLOCAL(out.pbData as *mut core::ffi::c_void));
        owned
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>> {
        unsafe {
            let input = blob(plain);
            let mut output = CRYPT_INTEGER_BLOB::default();
            CryptProtectData(
                &input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
            .map_err(|e| AppError::msg(format!("DPAPI encrypt failed: {e}")))?;
            Ok(take(&output))
        }
    }

    pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>> {
        unsafe {
            let input = blob(cipher);
            let mut output = CRYPT_INTEGER_BLOB::default();
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
            .map_err(|e| AppError::msg(format!("DPAPI decrypt failed: {e}")))?;
            Ok(take(&output))
        }
    }
}

#[cfg(windows)]
pub fn save_session(paths: &AppPaths, session: &Session) -> Result<()> {
    let raw = serde_json::to_vec(session)?;
    let cipher = dpapi::protect(&raw)?;
    std::fs::write(&paths.session_path, cipher)?;
    Ok(())
}

#[cfg(windows)]
pub fn load_session(paths: &AppPaths) -> Result<Option<Session>> {
    if !paths.session_path.exists() {
        return Ok(None);
    }
    let cipher = std::fs::read(&paths.session_path)?;
    let raw = dpapi::unprotect(&cipher)?;
    let session: Session = serde_json::from_slice(&raw)?;
    Ok(Some(session))
}

pub fn clear_session(paths: &AppPaths) {
    let _ = std::fs::remove_file(&paths.session_path);
}

#[cfg(not(windows))]
pub fn save_session(_paths: &AppPaths, _session: &Session) -> Result<()> {
    Err(AppError::msg("OmniDesk desktop session storage requires Windows"))
}

#[cfg(not(windows))]
pub fn load_session(_paths: &AppPaths) -> Result<Option<Session>> {
    Ok(None)
}
