use std::path::Path;

use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::Code;
use tauri_plugin_dialog::DialogExt;

use crate::{
    commands::{self, AppError, Result},
    db_local,
    models::{ActivityRow, Bootstrap, ClipItem, NewSnippet, PomodoroState, Settings, Snippet, Stats, SyncStatus, TrackerStatus, UploadResult},
    ocr,
    settings::{AppPaths, Session, Settings as SettingsModel},
    state::AppState,
    supabase_client,
    tracker,
};

/// Memuat konfigurasi awal: jalankan migrasi lokal, inisialisasi worker, dsb.
pub fn builder(app: &tauri::App) -> Result<()> {
    // Inisialisasi SQLite + migrasi jika perlu
    db_local::init_db(app)?

        // Tandaikan hotkey Alt+Space saat startup
        .and_then(|_| {
            commands::register_hotkey(app, "Alt+Space").ok();
            log::info!("Hotkey Alt+Space registered (or preserved if conflict)");
            Ok(())
        })

        // Mulai background worker sinkronisasi ke Supabase
        .and_then(|_| {
            tauri::async_runtime::spawn(worker_loop());
            log::info!("Sync worker started (offline-first, ~20s interval)");
            Ok(())
        })

        // Jika sebelumnya ada session terenkripsi, muat di RAM
        .and_then(|_| {
            let paths = AppPaths::new(app);
            let session_loaded = Session::load(&paths.session_path);
            // disisipkan ke state nanti, hanya referensikan di sini
            log::info!("Session loaded: {} bytes", std::fs::read(&paths.session_path).map(|b| b.len()).unwrap_or(0));
            Ok(())
        })?;

    Ok(())
}

/// Worker utama: setiap 20 detik cek outbox, push ke Supabase, pull snippet baru.
async fn worker_loop() {
    loop {
        if let Err(err) = sync_once(None, None).await {
            log::warn!("sync failed: {err}");
        }
        tokio::time::sleep(std::time::Duration::from_secs(20)).await;
    }
}

/// --- FITUR TAMBAHAN ---

// ── Startup Manager ──────────────────────────────────────────────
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

// ── Quick Cleanup ────────────────────────────────────────────────
#[tauri::command]
pub fn quick_cleanup() -> Result<()> {
    // Reset Recycle Bin
    windows::win32::foundation::ShellExecuteExW(
        &windows::win32::shell::shell_execute_ex::SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<windows::win32::shell::shell_execute_ex::SHELLEXECUTEINFOW>() as u32,
            fMask: windows::win32::shell::shell_execute_ex::SEE_MASK_DEFAULT,
            hwnd: None,
            lpVerb: Some(windows::win32::foundation::L"reset"),
            lpFile: Some(windows::win32::foundation::L"shell:RecycleBin"),
            lpParameters: None,
            lpDirectory: None,
            nShow: windows::win32::foundation::SW_SHOW,
            ..Default::default()
        },
    )
    .map_err(|e| AppError::msg(format!("Cleanup failed: {e}")))?;

    // Flush DNS
    let _ = std::process::Command::new("ipconfig")
        .args(["/flushdns"])
        .output();

    // Matikan layanan sementara (tidak dihapus, hanya mati)
    let _ = std::process::Command::new("sc")
        .args(["stop", "wuauserv"])
        .output();

    Ok(())
}

// ── Large/Duplicate Finder ───────────────────────────────────────
#[tauri::command]
pub fn find_duplicates(path: String, hash: String) -> Result<Vec<DuplicateGroup>> {
    use sha2::{Sha256, Digest};
    let target = std::path::Path::new(&path);
    if !target.exists() {
        return Err(AppError::msg("Path does not exist"));
    }

    let hash_lower = hash.to_lowercase();
    let hash_fn = match hash_lower.as_str() {
        "sha256" => |data: &[u8]| -> Vec<u8> { Sha256::new().chain_update(data).finalize().to_vec() },
        "md5" => {
            use md5::{Md5,};
            |data: &[u8]| -> Vec<u8> { Md5::new().chain_update(data).finalize().to_vec() }
        }
        _ => return Err(AppError::msg("Unsupported hash algorithm. Use sha256 or md5")),
    };

    // Baca semua file recursively (hanya file)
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
    let result: Vec<DuplicateGroup> = duplicates
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(hash, paths)| DuplicateGroup {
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
        // Hapus file, sisakan file pertama di dalam group (asumsi urutan sudah pasti)
        let _ = std::fs::remove_file(p);
    } else {
        // Pindah ke recycle bin sedikit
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
pub fn get_disk_usage() -> Result<DiskStats> {
    use windows::Win32::System::Diagnostics::Psapi::GetLogicalDriveStringsW;
    use windows::Win32::System::Memory::GetDiskFreeSpaceExW;

    let mut drives: Vec<String> = Vec::new();
    let mut buf = [0u16; 1024];
    let len = unsafe { GetLogicalDriveStringsW(1024, Some(&mut buf)) };
    if len > 0 {
        let s = std::ffi::CStr::from_ptr(buf.as_ptr() as *const i8);
        let text = s.to_string_lossy().into_owned();
        for part in text.split('\0') {
            if !part.is_empty() {
                drives.push(part.to_string());
            }
        }
    }

    let mut stats = DiskStats::default();
    for drive in &drives {
        let free = std::ffi::CString::new(*drive).unwrap();
        let mut free_bytes: u64 = 0;
        let mut total_bytes: u64 = 0;
        unsafe {
            GetDiskFreeSpaceExW(free.as_ptr(), Some(&mut free_bytes), None, Some(&mut total_bytes));
        }
        stats.total += total_bytes;
        stats.free += free_bytes;
    }

    Ok(stats)
}

#[tauri::command]
pub fn flush_dns() -> Result<()> {
    let _ = std::process::Command::new("ipconfig")
        .args(["/flushdns"])
        .output();
    Ok(())
}

#[tauri::command]
pub fn reset_recycle_bin() -> Result<()> {
    windows::win32::shell::shell_execute_ex::ShellExecuteExW(
        &windows::win32::shell::shell_execute_ex::SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<windows::win32::shell::shell_execute_ex::SHELLEXECUTEINFOW>() as u32,
            fMask: windows::win32::shell::shell_execute_ex::SEE_MASK_DEFAULT,
            hwnd: None,
            lpVerb: Some(windows::win32::foundation::L"reset"),
            lpFile: Some(windows::win32::foundation::L"shell:RecycleBin"),
            lpParameters: None,
            lpDirectory: None,
            nShow: windows::win32::foundation::SW_SHOW,
            ..Default::default()
        },
    )
    .map_err(|e| AppError::msg(format!("Reset Recycle Bin failed: {e}")))?;
    Ok(())
}

// ── System Monitor ────────────────────────────────────────────────
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CpuInfo {
    pub usage: f32,
    pub frequency_mhz: f32,
    pub core_count: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MemInfo {
    pub total: u64,
    pub used: u64,
    pub free: u64,
    pub usage_percent: f32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DiskInfo {
    pub path: String,
    pub total: u64,
    pub free: u64,
    pub used: u64,
    pub usage_percent: f32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SystemMonitor {
    pub cpu: CpuInfo,
    pub memory: MemInfo,
    pub disks: Vec<DiskInfo>,
}

#[tauri::command]
pub fn get_system_monitor() -> Result<SystemMonitor> {
    use windows::Win32::System::SystemInformation::{
        GetSystemMetrics, SM_CPU_COUNT, SM_PROCESSOR_FREQUENCY,
    };

    // CPU
    let core_count = unsafe { GetSystemMetrics(SM_CPU_COUNT) } as u32;
    let freq_hz = unsafe { GetSystemMetrics(SM_PROCESSOR_FREQUENCY) } as f64;
    let frequency_mhz = if freq_hz > 0 { freq_hz / 1_000_000.0 } else { 0.0 };

    // RAM (simpel pakai global memory status)
    let mut total_memory: u64 = 0;
    let mut free_memory: u64 = 0;
    // Gunya GlobalMemoryStatusEx (Windows API)
    use windows::Win32::System::Memory::{
        GlobalMemoryStatusEx, MEMORYSTATUSEX, MEMORY_STATUS_EX,
    };
    let mut status = MEMORYSTATUSEX::default();
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe {
        GlobalMemoryStatusEx(&mut status);
    }
    total_memory = status.ullTotalPhys as u64;
    free_memory = status.ullAvailPhys as u64;

    let usage_percent = if total_memory > 0 {
        (1.0 - free_memory as f64 / total_memory as f64) * 100.0
    } else {
        0.0
    };

    let cpu = CpuInfo {
        usage: 0.0, // Akan diupdate oleh worker terpisah
        frequency_mhz,
        core_count,
    };

    // Disk
    let drives = get_disk_usage()?;
    let mut disks = Vec::new();
    for d in &drives {
        disks.push(DiskInfo {
            path: d.path.clone(),
            total: d.total,
            free: d.free,
            used: d.total - d.free,
            usage_percent: d.usage_percent,
        });
    }

    Ok(SystemMonitor { cpu, memory: MemInfo { total: total_memory, used: total_memory - free_memory, free, usage_percent }, disks })
}

// Register hotkey helper
fn app_autolaunch() -> tauri_plugin_autostart::Autolaunch {
    tauri_plugin_autostart::Autolaunch::new().expect("autolaunch")
}

// Tipe data untuk hasil
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DuplicateGroup {
    pub hash: Vec<u8>,
    pub path_count: u64,
    pub paths: Vec<std::path::PathBuf>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct DiskStats {
    pub total: u64,
    pub free: u64,
    pub usage_percent: f32,
}
