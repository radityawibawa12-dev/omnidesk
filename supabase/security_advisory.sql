-- =============================================================================
-- OmniDesk — SECURITY ADVISORY (belum dijalankan)
-- =============================================================================
-- Temuan saat setup: 6 tabel public lama di proyek abscvemuyxhvumcpwavo masih
--  * RLS disabled
--  * dapat dibaca/ditulis dengan anon key (yang ada di client OmniDesk)
--
-- OmniDesk tidak memakai tabel-tabel ini, jadi migrasi utama sengaja TIDAK
-- mengubahnya. Tabel ini kemungkinan milik aplikasi lain di proyek yang sama.
--
-- Jalankan file ini hanya setelah kamu review. Setiap blok bisa dijalankan
-- terpisah. Sesuaikan kebijakan tulis (insert/update) dengan alur backend-mu:
-- kalau penulisan hanya lewat service role / Edge Function, cukup izinkan
-- SELECT untuk pemilik dan biarkan insert/update ke service role (bypass RLS).
-- =============================================================================

-- 1) PROFILES -----------------------------------------------------------------
-- profiles.id adalah auth user id (bukan kolom user_id terpisah).
alter table public.profiles enable row level security;

create policy "profiles_select_own" on public.profiles
  for select to authenticated
  using ((select auth.uid()) = id);

create policy "profiles_update_own" on public.profiles
  for update to authenticated
  using ((select auth.uid()) = id)
  with check ((select auth.uid()) = id);

-- Insert biasanya dibuat oleh trigger/auth hook (service role).
-- Uncomment kalau client memang boleh membuat profilnya sendiri:
-- create policy "profiles_insert_own" on public.profiles
--   for insert to authenticated
--   with check ((select auth.uid()) = id);

-- 2) PROJECTS -----------------------------------------------------------------
alter table public.projects enable row level security;

create policy "projects_select_own" on public.projects
  for select to authenticated
  using ((select auth.uid()) = user_id);

create policy "projects_insert_own" on public.projects
  for insert to authenticated
  with check ((select auth.uid()) = user_id);

create policy "projects_update_own" on public.projects
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);

create policy "projects_delete_own" on public.projects
  for delete to authenticated
  using ((select auth.uid()) = user_id);

-- 3) CLIPS --------------------------------------------------------------------
alter table public.clips enable row level security;

create policy "clips_select_own" on public.clips
  for select to authenticated
  using ((select auth.uid()) = user_id);

create policy "clips_insert_own" on public.clips
  for insert to authenticated
  with check ((select auth.uid()) = user_id);

create policy "clips_update_own" on public.clips
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);

create policy "clips_delete_own" on public.clips
  for delete to authenticated
  using ((select auth.uid()) = user_id);

-- 4) TRANSACTIONS -------------------------------------------------------------
-- Data pembayaran sebaiknya read-only untuk user. Penulisan via webhook /
-- service role (yang memang bypass RLS).
alter table public.transactions enable row level security;

create policy "transactions_select_own" on public.transactions
  for select to authenticated
  using ((select auth.uid()) = user_id);

-- 5) CREDIT_LEDGER ------------------------------------------------------------
-- Sama seperti transaksi: user hanya boleh membaca riwayat kreditnya.
alter table public.credit_ledger enable row level security;

create policy "credit_ledger_select_own" on public.credit_ledger
  for select to authenticated
  using ((select auth.uid()) = user_id);

-- 6) DEVICE_FINGERPRINTS ------------------------------------------------------
-- Tabel anti-abuse lintas akun. Tidak punya kolom user_id dan tidak boleh
-- dibaca client sama sekali. Aktifkan RLS TANPA policy: anon/authenticated
-- ditolak, service role tetap bisa mengakses.
alter table public.device_fingerprints enable row level security;

-- Tidak ada policy = deny all untuk anon/authenticated. Itu yang diinginkan.

-- =============================================================================
-- VERIFIKASI
-- =============================================================================
-- Semua tabel harus menunjukkan rowsecurity = true:
--
--   select tablename, rowsecurity
--   from pg_tables
--   where schemaname = 'public'
--     and tablename in (
--       'profiles','projects','clips','transactions',
--       'credit_ledger','device_fingerprints'
--     )
--   order by tablename;
--
-- Uji dengan anon key (harus 0 baris / error), lalu dengan akun A (hanya
-- baris milik A). Jangan lupa cek policy yang sudah ada agar tidak bentrok:
--
--   select schemaname, tablename, policyname, cmd, roles, qual, with_check
--   from pg_policies
--   where schemaname = 'public'
--   order by tablename, policyname;
-- =============================================================================
