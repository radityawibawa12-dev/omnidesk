use std::path::Path;

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
};
use arboard::Clipboard;

use crate::db_local;
use crate::error::AppError;
use crate::models::{AuthState, ClipItem, NewSnippet, Settings as SettingsModel, SyncStatus, UploadResult};
use crate::state::AppState;

const SESSION_FILE: &str = "session.bin";

/// Settings menyimpan preferensi pengguna.
/// Kredensial Supabase sekarang disimpan di Supabase GoTrue session (cookie),
/// tidak lagi disimpan di file .env lokal. User hanya perlu isi URL + key saat
/// pertama kali atau ganti di tab Settings — data akan disimpan ke session
/// terenkripsi DPAPI di %APPDATA%\OmniDesk\session.bin.
#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct Settings {
    /// Nama device (dapat diubah user).
    pub device_name: String,
    /// Hotkey global (sebagai string, diparse di Rust).
    pub hotkey: String,
    /// Retention waktu menyimpan data di Supabase (hari), 1..365.
    pub retention_days: u16,
    /// Maksimal ukuran upload per file (MB), 1..100.
    pub max_upload_mb: u16,
    /// Auto-start di startup Windows.
    pub autostart: bool,
    /// Apakah mencatat clipboard (teks + gambar).
    pub watch_clipboard: bool,
    /// Apakah melacak aktivitas aplikasi foreground.
    pub tracker_enabled: bool,
    /// Supabase URL — diset saat konfigurasi pertama, bisa diubah di sini.
    /// Di-build bersama binary (build.rs) tapi bisa ditimpa runtime.
    #[serde(skip)]
    pub supabase_url: String,
    /// Supabase anon key — sama, diset runtime.
    #[serde(skip)]
    pub anon_key: String,
}

impl Settings {
    /// Buat Settings dengan nilai default.
    pub fn new() -> Self {
        Self {
            device_name: "windows-pc".into(),
            hotkey: "Alt+Space".into(),
            retention_days: 30,
            max_upload_mb: 20,
            autostart: false,
            watch_clipboard: true,
            tracker_enabled: true,
            supabase_url: String::new(),
            anon_key: String::new(),
        }
    }

    /// Cek apakah setting sudah terisi URL + key minimal.
    pub fn is_configured(&self) -> bool {
        self.supabase_url.starts_with("http") && !self.anon_key.is_empty()
    }

    /// Simpan ke SQLite + enkripsi ke DPAPI.
    pub async fn save(&self, pool: &sqlx::SqlitePool) -> Result<()> {
        // Serialize JSON
        let json = serde_json::to_string(self).map_err(|e| AppError::msg(format!("serialize settings: {e}")))?;

        // Enkripsi DPAPI sebelum disimpan ke disk
        let data = json.as_bytes();
        let mut blob_in = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pData: data.as_ptr() as *mut u8,
        };
        let mut blob_out = CRYPT_INTEGER_BLOB::default();

        let result = unsafe {
            CryptProtectData(
                &blob_in as *const _,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob_out,
            )
        };

        if result == false {
            return Err(AppError::msg("Gagal mengenkripsi session dengan DPAPI"));
        }

        // Tulis file terenkripsi
        let paths = AppPaths::new(&crate::settings::get_app_dir()?);
        std::fs::create_dir_all(&paths.data_dir)?;
        let session_path = paths.session_path;
        std::fs::write(&session_path, std::slice::from_raw_parts(blob_out.pData, blob_out.cbData as usize))?;

        // Lepaskan memori DPAPI
        unsafe {
            LocalFree(blob_out.pData as *mut _);
        }

        // Simpan juga referensi ke SQLite (tidak enkripsi, tapi baris meta saja)
        sqlx::query(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('config', ?1)",
        )
        .bind(&json)
        .execute(pool)
        .await
        .map_err(|e| AppError::msg(format!("gagal simpan setting ke DB: {e}")))?;

        Ok(())
    }

    /// Muat setting dari DPAPI + SQLite.
    pub async fn load_from_dapi(pool: &sqlx::SqlitePool) -> Result<Self> {
        // Coba muat dari file terenkripsi dulu
        let paths = AppPaths::new(&crate::settings::get_app_dir()?);
        if std::fs::exists(&paths.session_path).unwrap_or(false) {
            let encrypted = std::fs::read(&paths.session_path).map_err(|e| {
                AppError::msg(format!("gagal baca session terenkripsi: {e}"))
            })?;

            let mut blob_in = CRYPT_INTEGER_BLOB {
                cbData: encrypted.len() as u32,
                pData: encrypted.as_ptr() as *mut u8,
            };

            let mut blob_out = CRYPT_INTEGER_BLOB::default();

            let result = unsafe {
                CryptUnprotectData(
                    &blob_in as *const _,
                    None,
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut blob_out,
                )
            };

            if result == false {
                // Jika gagal (misal mesin baru), ambil dari SQLite fallback
                let row = sqlx::query_optional(
                    "SELECT value FROM settings WHERE key = 'config'",
                )
                .fetch_optional(pool)
                .await
                .map_err(|e| AppError::msg(format!("gagal load setting SQLite: {e}")))?;

                if let Some(row) = row {
                    let json: Self = serde_json::from_str(&row.unwrap_or_default())
                        .map_err(|e| AppError::msg(format!("parse setting JSON: {e}")))?;
                    return Ok(json);
                }
                return Err(AppError::msg("Gagal mendekripsi session dan tidak ada fallback"));
            }

            // Konversi ke String
            let len = blob_out.cbData as usize;
            let decrypted_bytes = std::slice::from_raw_parts(blob_out.pData, len);
            let json_str = String::from_utf8_lossy(decrypted_bytes).to_string();

            // Lepaskan memori
            unsafe {
                LocalFree(blob_out.pData as *mut _);
            }

            // Parse JSON ke Settings
            let mut settings: Self = serde_json::from_str(&json_str)
                .map_err(|e| AppError::msg(format!("parse setting JSON dari DPAPI: {e}")))?;

            // Simpan juga ke SQLite untuk fallback
            let json = serde_json::to_string(&settings).map_err(|e| {
                AppError::msg(format!("serialize settings after load: {e}"))
            })?;
            sqlx::query(
                "INSERT OR REPLACE INTO settings (key, value) VALUES ('config', ?1)",
            )
            .bind(&json)
            .execute(pool)
            .await
            .map_err(|e| AppError::msg(format!("gagal simpan ke DB: {e}")))?;

            return Ok(settings);
        }

        // Fallback ke SQLite kalau file tidak ada
        let row = sqlx::query_optional(
            "SELECT value FROM settings WHERE key = 'config'",
        )
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::msg(format!("gagal load setting SQLite: {e}")))?;

        if let Some(row) = row {
            let settings: Self = serde_json::from_str(&row.unwrap_or_default())
                .map_err(|e| AppError::msg(format!("parse setting JSON dari SQLite: {e}")))?;
            return Ok(settings);
        }

        // Buat default baru
        let mut def = Self::new();
        // Simpan ke file dan DB
        def.save(pool).await?;
        Ok(def)
    }
}

/// Dapatkan direktori aplikasi (%APPDATA%\OmniDesk).
pub fn get_app_dir() -> Result<std::path::PathBuf> {
    dirs::data_dir()
        .map(|mut d| {
            d.push("OmniDesk");
            d
        })
        .map_err(|e| AppError::msg(format!("gagal dapatkan app dir: {e}")))
}

/// Baca setting dari SQLite (fallback).
pub async fn read_settings_from_db(pool: &sqlx::SqlitePool) -> Result<Settings> {
    let row = sqlx::query_optional(
        "SELECT value FROM settings WHERE key = 'config'",
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::msg(format!("gagal baca setting DB: {e}")))?;

    if let Some(row) = row {
        let s: Settings = serde_json::from_str(&row.unwrap_or_default())
            .map_err(|e| AppError::msg(format!("parse setting dari JSON: {e}")))?;
        Ok(s)
    } else {
        let mut s = Settings::new();
        s.save(pool).await?;
        Ok(s)
    }
}

// --- Helper: baca/ tulis ke clipboard ---

/// Copy teks ke clipboard lokal.
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut clipboard = arboard::Clipboard::new()?;
    clipboard.set_text(text.to_string())?;
    Ok(())
}

// --- DPAPI helpers ---

/// Enkript data dengan DPAPI.
pub fn protect_data(data: &[u8]) -> Result<Vec<u8>> {
    let mut blob_in = windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pData: data.as_ptr() as *mut u8,
    };
    let mut blob_out = windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB::default();

    let result = unsafe {
        CryptProtectData(
            &blob_in,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut blob_out,
        )
    };

    if result == false {
        return Err(AppError::msg("Gagal enkripsi DPAPI"));
    }

    let encrypted_len = blob_out.cbData as usize;
    let encrypted = std::slice::from_raw_parts(blob_out.pData, encrypted_len).to_vec();

    // Lepaskan memori
    unsafe {
        windows::Win32::Foundation::LocalFree(blob_out.pData as *mut _);
    }

    Ok(encrypted)
}

/// Dekripsi data dengan DPAPI.
pub fn unprotect_data(encrypted: &[u8]) -> Result<Vec<u8>> {
    let mut blob_in = windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
        cbData: encrypted.len() as u32,
        pData: encrypted.as_ptr() as *mut u8,
    };
    let mut blob_out = windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB::default();

    let result = unsafe {
        CryptUnprotectData(
            &blob_in,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut blob_out,
        )
    };

    if result == false {
        return Err(AppError::msg("Gagal dekripsi DPAPI"));
    }

    let decrypted_len = blob_out.cbData as usize;
    let decrypted = std::slice::from_raw_parts(blob_out.pData, decrypted_len).to_vec();

    // Lepaskan memori
    unsafe {
        windows::Win32::Foundation::LocalFree(blob_out.pData as *mut _);
    }

    Ok(decrypted)
}

// --- AppPaths ---
#[derive(Clone)]
pub struct AppPaths {
    pub data_dir: std::path::PathBuf,
    pub session_path: std::path::PathBuf,
    pub screenshots_dir: std::path::PathBuf,
}

impl AppPaths {
    pub fn new(base: &std::path::PathBuf) -> Self {
        let data_dir = base.join("OmniDesk");
        let session_path = data_dir.join("session.bin");
        let screenshots_dir = data_dir.join("screenshots");

        std::fs::create_dir_all(&data_dir).ok();
        std::fs::create_dir_all(&screenshots_dir).ok();

        Self {
            data_dir,
            session_path,
            screenshots_dir,
        }
    }
}

// --- Session ---
#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct Session {
    pub user_id: String,
    pub email: String,
    pub expires_at: i64,
}

impl Session {
    pub fn load(path: &std::path::PathBuf) -> Option<Self> {
        if !path.exists() {
            return None;
        }
        let encrypted = std::fs::read(path).ok()?;
        let mut blob_in = windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
            cbData: encrypted.len() as u32,
            pData: encrypted.as_ptr() as *mut u8,
        };
        let mut blob_out = windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB::default();

        let result = unsafe {
            CryptUnprotectData(
                &blob_in as *const _,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob_out,
            )
        };

        if result == false {
            return None;
        }

        let len = blob_out.cbData as usize;
        let decrypted = std::slice::from_raw_parts(blob_out.pData, len).to_vec();

        unsafe {
            windows::Win32::Foundation::LocalFree(blob_out.pData as *mut _);
        }

        let json_str = String::from_utf8_lossy(&decrypted).to_string();
        serde_json::from_str::<Self>(&json_str).ok()
    }
}