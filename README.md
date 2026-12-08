# OmniDesk

Launcher utilitas Windows serba-ada dalam satu jendela kecil. Tekan **Alt + Space** kapan saja untuk memunculkan command palette yang berisi clipboard history, vault snippet, screenshot + OCR, timer fokus, dan file drop ke cloud.

Seluruh data ditulis **lokal dulu** (SQLite) lalu disinkronkan ke Supabase secara offline-first. Jadi app tetap jalan penuh saat internet mati.

---

## Fitur

| Tab | Kemampuan |
| --- | --- |
| **Clipboard** | Menangkap teks & gambar dari clipboard Windows, riwayat dengan pencarian, pin, hapus, pause capture. |
| **Snippets** | Vault potongan kode/teks dengan kategori, pin, edit, hapus, dan sinkron dua arah. |
| **Screenshot** | Capture seluruh virtual desktop (multi-monitor), OCR lokal via `Windows.Media.Ocr`, preview, upload ke bucket privat + signed URL 7 hari. |
| **Focus** | Pomodoro (25/5, 50/10, 90/20) yang hidup di backend Rust + tracker aplikasi foreground per hari. |
| **File drop** | Drag & drop / browse file, upload ke `omnidesk-uploads`, salin signed URL. |
| **Settings** | Akun Supabase, koneksi, retensi, hotkey, autostart, status sync, plus fitur baru. |

Ikon tray menyediakan: buka, pause clipboard, pause tracker, sync now, quit.

---

## Stack

- **Shell**: Tauri v2 (Rust) + tray icon + global shortcut.
- **UI**: React 18 + TypeScript + Tailwind CSS + Vite.
- **Lokal**: SQLite via `sqlx` (WAL), outbox pattern untuk sinkronisasi.
- **Cloud**: Supabase (Postgres + Auth GoTrue + Storage), dipanggil lewat REST dari Rust.
- **Windows APIs**: `arboard` (clipboard), GDI (screen capture), WinRT OCR, DPAPI (enkripsi session), `windows` 0.58.
- **Fitur tambahan**: Startup Manager, Duplicate Finder, Quick Cleanup, System Monitor.

---

## Struktur proyek

```
omnidesk/
├─ src/                      # React UI
│  ├─ App.tsx                # shell + event wiring + shortcut
│  ├─ components/            # TopBar, Sidebar, StatusBar, Modal, ui
│  ├─ tabs/                  # Clipboard, Snippets, Screenshot, Focus, Files, Settings
│  └─ lib/                   # api.ts (invoke wrapper + demo fallback), types.ts, format.ts
├─ src-tauri/
│  ├─ src/
│  │  ├─ lib.rs              # builder, plugin, worker, command registry
│  │  ├─ tray.rs             # tray menu + global hotkey + show/hide
│  │  ├─ clipboard.rs        # polling clipboard -> SQLite -> outbox
│  │  ├─ screenshot.rs       # GDI virtual-screen capture + PNG
│  │  ├─ ocr.rs              # WinRT OCR
│  │  ├─ tracker.rs          # foreground-app tracker + pomodoro
│  │  ├─ supabase_client.rs  # auth, push outbox, pull snippets, storage
│  │  ├─ db_local.rs         # SQLite queries + outbox
│  │  └─ settings.rs         # settings + DPAPI session store
│  ├─ migrations/0001_init.sql
│  ├─ capabilities/default.json
│  └─ tauri.conf.json
├─ supabase/migrations/0001_omnidesk_core_schema.sql
├─ supabase/security_advisory.sql
└─ scripts/gen-icons.cjs
```

---

## Prasyarat

- Windows 10/11 (WebView2 sudah terpasang di mayoritas mesin).
- **Node.js 20+** dan npm.
- **Rust stable** via `rustup` (toolchain MSVC) + Visual Studio Build Tools (C++).
- Paket bahasa Windows dengan dukungan OCR (mis. English) untuk fitur OCR.

---

## Menjalankan

```powershell
cd C:\Users\Radit\Projects\omnidesk
npm install
npm run tauri:dev      # mode desktop (Rust + React)
```

Build installer NSIS:

```powershell
npm run tauri:build     # hasil: src-tauri/target/release/bundle/nsis
```

Hasil build:

- `src-tauri/target/release/omnidesk.exe` — binary portable (jalankan langsung)
- `src-tauri/target/release/bundle/nsis/OmniDesk_0.1.0_x64-setup.exe` — installer per-user (tidak butuh admin)

### Build lewat GitHub Actions

`.github/workflows/release.yml` sudah disiapkan. Push tag versi untuk memicu build otomatis di runner `windows-latest`:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

Workflow akan membuat **draft GitHub Release** berisi installer NSIS + binary portable. Bisa juga dijalankan manual dari tab **Actions → Release → Run workflow**.

**Rilis publik di-build dengan `OMNIDESK_SKIP_EMBED=1`**, jadi **tidak ada kredensial Supabase yang tertanam** di binary. Isi URL + anon key di tab Settings saat pertama kali dibuka. Kalau kamu tetap ingin menanam default lewat CI, hapus env `OMNIDESK_SKIP_EMBED` di workflow dan tambahkan repo secrets `VITE_SUPABASE_URL` dan `VITE_SUPABASE_ANON_KEY`.

Hanya UI di browser (data demo, tanpa backend):

```powershell
npm run dev             # http://localhost:1420
```

### Environment

`.env` di root berisi kredensial proyek Supabase aktif untuk **build lokal** (jika `OMNIDESK_SKIP_EMBED` tidak di-set). Untuk **rilis publik**, build dengan `OMNIDESK_SKIP_EMBED=1` agar binary bersih tanpa kredensial:

```powershell
# Build publik: tidak ada kredensial yang tertanem
$env:OMNIDESK_SKIP_EMBED = "1"
npm run tauri:build
```

```powershell
# Build lokal dengan kredensial terpain (untuk pengembangan cepat)
npm run tauri:build
```

Anon key memang aman dikirim di client selama **RLS** aktif di semua tabel; key tetap bisa diisi/ditimpa dari tab Settings.

> Ganti proyek: cukup edit `.env` (build lokal tanpa `OMNIDESK_SKIP_EMBED`), atau isi URL + anon key baru di Settings.

---

## Model sinkronisasi

1. Aksi user (copy, create snippet, activity tick) **selalu** commit ke SQLite dulu.
2. Setiap write penting menambahkan baris ke tabel `outbox`.
3. Worker Rust berjalan tiap ~20 detik:
   - mengambil outbox (maks 25 baris) dan mengirimnya ke Supabase REST/RPC;
   - sukses → hapus dari outbox, tandai lokal `synced`;
   - gagal → simpan `last_error` dan berhenti sampai tick berikutnya.
4. Tiap siklus sukses juga **pull** snippet yang `updated_at`-nya lebih baru (cursor disimpan di tabel `kv`), sehingga perubahan dari device lain masuk dalam hitungan detik tanpa WebSocket.
5. Konflik snippet: edit lokal yang belum tersinkron (`dirty = 1`) menang sampai berhasil di-push.

Ini bukan realtime instan, tapi near-realtime dan tahan offline. Untuk kebutuhan realtime ketat, tabel `snippets` dan `clipboard_sync` sudah ditambahkan ke publication `supabase_realtime`.

---

## Skema Supabase

File reproduksi: `supabase/migrations/0001_omnidesk_core_schema.sql`.

- `snippets` — `id, user_id, title, content, category, is_pinned, created_at, updated_at`
- `clipboard_sync` — `id, user_id, content, device_name, local_id, created_at`
- `activity_logs` — `id, user_id, app_name, duration_seconds, logged_date, created_at`
- Bucket privat `omnidesk-uploads` (25 MB/objek).
- RPC `omnidesk_log_activity(p_app_name, p_seconds, p_date)` untuk agregasi harian atomik.
- RLS aktif di ketiga tabel: `auth.uid() = user_id` untuk select/insert/update/delete.
- Storage: objek wajib berada di `<auth.uid()>/...` (dicek lewat `storage.foldername`).

### Menjalankan migrasi

Kalau memakai Supabase CLI:

```powershell
supabase link --project-ref abscvemuyxhvumcpwavo
supabase db push
```

Atau tempel isi file migrasi ke SQL Editor. Migrasi ini idempoten (`create table if not exists`, `on conflict`), jadi aman dijalankan ulang.

---

## Keamanan

- Session GoTrue disimpan terenkripsi dengan **DPAPI** (`CryptProtectData`) di `%APPDATA%\OmniDesk\session.bin`; file bocor pun tidak bisa didekripsi di mesin lain.
- Semua request ke Supabase memakai `apikey` + `Bearer` access token user.
- Tidak ada service-role key di client.
- OCR dan screenshot sepenuhnya on-device; baru menyentuh jaringan saat kamu menekan **Share**.
- Activity tracker hanya mencatat **nama aplikasi** dan durasi, bukan judul window, isi dokumen, atau keystroke.

> **Penting:** ada 6 tabel lama di proyek Supabase yang masih **RLS-disabled** dan tidak disentuh oleh migrasi ini. Lihat `supabase/security_advisory.sql` sebelum membuka akses publik lebih jauh.

---

## Shortcut

| Tombol | Aksi |
| --- | --- |
| `Alt + Space` | Tampilkan / sembunyikan OmniDesk |
| `Ctrl + K` | Fokus ke kolom pencarian |
| `Ctrl + 1` … `Ctrl + 6` | Pindah tab |
| `Esc` | Bersihkan pencarian, lalu sembunyikan window |

---

## Troubleshooting

- **OCR error "Windows OCR is unavailable"** → pasang language pack dengan OCR (Settings → Time & Language → Language → tambahkan English (US), lalu opsi Optical character recognition). Screenshot tetap tersimpan tanpa OCR.
- **Hotkey tidak berfungsi** → kombinasi mungkin dipakai app lain. Ganti di Settings; kalau gagal, OmniDesk mempertahankan hotkey sebelumnya dan menulis warning ke log.
- **Sync "Not signed in"** → buat akun lewat tab Settings. Kalau email confirmation aktif di Supabase, cek inbox lalu sign in.
- **Upload 401/403** → pastikan bucket `omnidesk-uploads` ada dan policy storage dari migrasi sudah terpasang.
- **`cargo check` gagal karena WebView2** → install *WebView2 Runtime* atau pastikan Visual Studio Build Tools + Windows SDK tersedia.

---

## Lisensi

Proyek pribadi. Tambahkan lisensi sesuai kebutuhan sebelum distribusi.