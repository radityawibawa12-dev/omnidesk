-- OmniDesk local-first store (SQLite).
-- Everything is written here first; Supabase is an eventually-consistent mirror.

create table if not exists clip_items (
    id            text primary key,
    content       text not null,
    kind          text not null default 'text',   -- text | image
    source_app    text,
    preview       text,
    created_at    text not null,
    pinned        integer not null default 0,
    synced        integer not null default 0,
    content_hash  text not null
);

create unique index if not exists clip_items_hash_uidx on clip_items (content_hash);
create index if not exists clip_items_created_idx on clip_items (created_at desc);
create index if not exists clip_items_synced_idx on clip_items (synced);

create table if not exists snippets (
    id          text primary key,
    title       text not null default '',
    content     text not null,
    category    text not null default 'general',
    is_pinned   integer not null default 0,
    created_at  text not null,
    updated_at  text not null,
    dirty       integer not null default 1,
    deleted     integer not null default 0
);

create index if not exists snippets_created_idx on snippets (created_at desc);

create table if not exists activity (
    id                integer primary key autoincrement,
    app_name          text not null,
    duration_seconds  integer not null default 0,
    synced_seconds    integer not null default 0,
    logged_date       text not null
);

create unique index if not exists activity_app_day_uidx on activity (app_name, logged_date);

create table if not exists kv (
    key    text primary key,
    value  text not null
);

create table if not exists outbox (
    id          integer primary key autoincrement,
    entity      text not null,          -- clipboard | snippet | activity
    entity_id   text not null,
    op          text not null,          -- insert | upsert | delete | add
    payload     text not null,
    attempts    integer not null default 0,
    last_error  text,
    created_at  text not null
);

create index if not exists outbox_created_idx on outbox (created_at);
