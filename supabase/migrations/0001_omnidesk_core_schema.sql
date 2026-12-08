-- =============================================================================
-- OmniDesk — core schema, RLS, storage and realtime
-- Project: abscvemuyxhvumcpwavo (ap-northeast-1)
-- Applied through the Supabase MCP migration `omnidesk_core_schema`.
-- This file is the reproducible copy for source control.
-- =============================================================================

-- 1) SNIPPETS -----------------------------------------------------------------
create table if not exists public.snippets (
  id          uuid primary key default gen_random_uuid(),
  user_id     uuid not null references auth.users (id) on delete cascade,
  title       text not null default '',
  content     text not null,
  category    text not null default 'general',
  is_pinned   boolean not null default false,
  created_at  timestamptz not null default now(),
  updated_at  timestamptz not null default now()
);

create index if not exists snippets_user_created_idx
  on public.snippets (user_id, created_at desc);
create index if not exists snippets_user_category_idx
  on public.snippets (user_id, category);

-- 2) CLIPBOARD SYNC -----------------------------------------------------------
create table if not exists public.clipboard_sync (
  id           uuid primary key default gen_random_uuid(),
  user_id      uuid not null references auth.users (id) on delete cascade,
  content      text not null,
  device_name  text not null default 'unknown-device',
  local_id     text,
  created_at   timestamptz not null default now()
);

-- Offline-first devices retry idempotently: one local row -> one remote row.
create unique index if not exists clipboard_sync_user_local_uidx
  on public.clipboard_sync (user_id, local_id)
  where local_id is not null;
create index if not exists clipboard_sync_user_created_idx
  on public.clipboard_sync (user_id, created_at desc);

-- 3) ACTIVITY LOGS ------------------------------------------------------------
create table if not exists public.activity_logs (
  id                uuid primary key default gen_random_uuid(),
  user_id           uuid not null references auth.users (id) on delete cascade,
  app_name          text not null,
  duration_seconds  integer not null default 0 check (duration_seconds >= 0),
  logged_date       date not null default current_date,
  created_at        timestamptz not null default now()
);

create unique index if not exists activity_logs_user_app_day_uidx
  on public.activity_logs (user_id, app_name, logged_date);
create index if not exists activity_logs_user_date_idx
  on public.activity_logs (user_id, logged_date desc);

-- 4) updated_at trigger -------------------------------------------------------
create or replace function public.omnidesk_touch_updated_at()
returns trigger
language plpgsql
as $$
begin
  new.updated_at = now();
  return new;
end;
$$;

drop trigger if exists snippets_touch_updated_at on public.snippets;
create trigger snippets_touch_updated_at
  before update on public.snippets
  for each row execute function public.omnidesk_touch_updated_at();

-- 5) ROW LEVEL SECURITY -------------------------------------------------------
alter table public.snippets       enable row level security;
alter table public.clipboard_sync enable row level security;
alter table public.activity_logs  enable row level security;

-- snippets
create policy "snippets_select_own" on public.snippets
  for select to authenticated using ((select auth.uid()) = user_id);
create policy "snippets_insert_own" on public.snippets
  for insert to authenticated with check ((select auth.uid()) = user_id);
create policy "snippets_update_own" on public.snippets
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);
create policy "snippets_delete_own" on public.snippets
  for delete to authenticated using ((select auth.uid()) = user_id);

-- clipboard_sync
create policy "clipboard_sync_select_own" on public.clipboard_sync
  for select to authenticated using ((select auth.uid()) = user_id);
create policy "clipboard_sync_insert_own" on public.clipboard_sync
  for insert to authenticated with check ((select auth.uid()) = user_id);
create policy "clipboard_sync_update_own" on public.clipboard_sync
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);
create policy "clipboard_sync_delete_own" on public.clipboard_sync
  for delete to authenticated using ((select auth.uid()) = user_id);

-- activity_logs
create policy "activity_logs_select_own" on public.activity_logs
  for select to authenticated using ((select auth.uid()) = user_id);
create policy "activity_logs_insert_own" on public.activity_logs
  for insert to authenticated with check ((select auth.uid()) = user_id);
create policy "activity_logs_update_own" on public.activity_logs
  for update to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);
create policy "activity_logs_delete_own" on public.activity_logs
  for delete to authenticated using ((select auth.uid()) = user_id);

-- 6) Atomic daily upsert used by the tracker ----------------------------------
create or replace function public.omnidesk_log_activity(
  p_app_name text,
  p_seconds integer,
  p_date date default current_date
)
returns void
language plpgsql
security invoker
set search_path = public
as $$
declare
  v_uid uuid := auth.uid();
begin
  if v_uid is null then
    raise exception 'not authenticated';
  end if;
  if p_seconds is null or p_seconds <= 0 then
    return;
  end if;

  insert into public.activity_logs (user_id, app_name, duration_seconds, logged_date)
  values (v_uid, p_app_name, p_seconds, coalesce(p_date, current_date))
  on conflict (user_id, app_name, logged_date)
  do update set duration_seconds = public.activity_logs.duration_seconds + excluded.duration_seconds;
end;
$$;

revoke all on function public.omnidesk_log_activity(text, integer, date) from public, anon;
grant execute on function public.omnidesk_log_activity(text, integer, date) to authenticated;

-- 7) PRIVATE STORAGE BUCKET ---------------------------------------------------
insert into storage.buckets (id, name, public, file_size_limit)
values ('omnidesk-uploads', 'omnidesk-uploads', false, 26214400)
on conflict (id) do update
  set public = false,
      file_size_limit = excluded.file_size_limit;

-- Objects must live under "<auth.uid()>/..." so ownership is provable from the
-- path alone. Upload with: `${userId}/${timestamp}-${filename}`.
create policy "omnidesk_objects_select_own" on storage.objects
  for select to authenticated
  using (
    bucket_id = 'omnidesk-uploads'
    and (storage.foldername(name))[1] = (select auth.uid())::text
  );

create policy "omnidesk_objects_insert_own" on storage.objects
  for insert to authenticated
  with check (
    bucket_id = 'omnidesk-uploads'
    and (storage.foldername(name))[1] = (select auth.uid())::text
  );

create policy "omnidesk_objects_update_own" on storage.objects
  for update to authenticated
  using (
    bucket_id = 'omnidesk-uploads'
    and (storage.foldername(name))[1] = (select auth.uid())::text
  )
  with check (
    bucket_id = 'omnidesk-uploads'
    and (storage.foldername(name))[1] = (select auth.uid())::text
  );

create policy "omnidesk_objects_delete_own" on storage.objects
  for delete to authenticated
  using (
    bucket_id = 'omnidesk-uploads'
    and (storage.foldername(name))[1] = (select auth.uid())::text
  );

-- 8) REALTIME -----------------------------------------------------------------
-- Snippets and clipboard changes are broadcast to other signed-in devices.
alter publication supabase_realtime add table public.snippets;
alter publication supabase_realtime add table public.clipboard_sync;
