use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};

use crate::error::Result;
use crate::models::{ActivityRow, ClipItem, Snippet};
use crate::settings::AppPaths;

pub struct NewClip {
    pub id: String,
    pub content: String,
    pub kind: String,
    pub source_app: Option<String>,
    pub preview: Option<String>,
    pub created_at: String,
    pub hash: String,
}

pub struct OutboxRow {
    pub id: i64,
    pub entity: String,
    pub entity_id: String,
    pub op: String,
    pub payload: Value,
}

pub async fn init(paths: &AppPaths) -> Result<SqlitePool> {
    let options = SqliteConnectOptions::new()
        .filename(&paths.db_path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(std::time::Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

// --------------------------------------------------------------------------
// key/value
// --------------------------------------------------------------------------

pub async fn kv_get(pool: &SqlitePool, key: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar::<_, String>("select value from kv where key = ?1")
            .bind(key)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn kv_set(pool: &SqlitePool, key: &str, value: &str) -> Result<()> {
    sqlx::query(
        "insert into kv (key, value) values (?1, ?2)
         on conflict(key) do update set value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

// --------------------------------------------------------------------------
// clipboard
// --------------------------------------------------------------------------

/// Returns the new clip id when this content is new; `None` when the same
/// content was already in the vault (the timestamp is refreshed instead).
pub async fn insert_clip(
    pool: &SqlitePool,
    clip: &NewClip,
    device_name: &str,
) -> Result<Option<String>> {
    let mut tx = pool.begin().await?;

    let existing: Option<String> =
        sqlx::query_scalar("select id from clip_items where content_hash = ?1")
            .bind(&clip.hash)
            .fetch_optional(&mut *tx)
            .await?;

    if let Some(id) = existing {
        sqlx::query("update clip_items set created_at = ?1, source_app = ?2 where id = ?3")
            .bind(&clip.created_at)
            .bind(&clip.source_app)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(None);
    }

    sqlx::query(
        "insert into clip_items
            (id, content, kind, source_app, preview, created_at, pinned, synced, content_hash)
         values (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, ?7)",
    )
    .bind(&clip.id)
    .bind(&clip.content)
    .bind(&clip.kind)
    .bind(&clip.source_app)
    .bind(&clip.preview)
    .bind(&clip.created_at)
    .bind(&clip.hash)
    .execute(&mut *tx)
    .await?;

    let payload = json!({
        "id": clip.id,
        "content": clip.content,
        "device_name": device_name,
        "local_id": clip.id,
        "created_at": clip.created_at,
    });

    enqueue_with(&mut tx, "clipboard", &clip.id, "insert", &payload).await?;
    tx.commit().await?;

    Ok(Some(clip.id.clone()))
}

fn clip_from_row(row: &sqlx::sqlite::SqliteRow) -> ClipItem {
    ClipItem {
        id: row.get("id"),
        content: row.get("content"),
        kind: row.get("kind"),
        source_app: row.get("source_app"),
        preview: row.get("preview"),
        created_at: row.get("created_at"),
        pinned: row.get::<i64, _>("pinned") != 0,
        synced: row.get::<i64, _>("synced") != 0,
    }
}

pub async fn list_clips(pool: &SqlitePool, search: &str, limit: i64) -> Result<Vec<ClipItem>> {
    let trimmed = search.trim();
    let pattern = format!("%{}%", trimmed.to_lowercase());

    let rows = sqlx::query(
        "select id, content, kind, source_app, preview, created_at, pinned, synced
         from clip_items
         where (?1 = '' or lower(content) like ?2)
         order by pinned desc, created_at desc
         limit ?3",
    )
    .bind(trimmed)
    .bind(&pattern)
    .bind(limit.clamp(1, 500))
    .fetch_all(pool)
    .await?;

    Ok(rows.iter().map(clip_from_row).collect())
}

pub async fn clip_by_id(pool: &SqlitePool, id: &str) -> Result<Option<ClipItem>> {
    let row = sqlx::query(
        "select id, content, kind, source_app, preview, created_at, pinned, synced
         from clip_items where id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.as_ref().map(clip_from_row))
}

pub async fn delete_clip(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("delete from clip_items where id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    enqueue(pool, "clipboard", id, "delete", &json!({ "id": id })).await?;
    Ok(())
}

pub async fn toggle_clip_pin(pool: &SqlitePool, id: &str) -> Result<bool> {
    sqlx::query("update clip_items set pinned = 1 - pinned where id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    let pinned: Option<i64> = sqlx::query_scalar("select pinned from clip_items where id = ?1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(pinned.unwrap_or(0) != 0)
}

pub async fn clear_clips(pool: &SqlitePool, keep_pinned: bool) -> Result<()> {
    let ids: Vec<String> = if keep_pinned {
        sqlx::query_scalar("select id from clip_items where pinned = 0")
            .fetch_all(pool)
            .await?
    } else {
        sqlx::query_scalar("select id from clip_items")
            .fetch_all(pool)
            .await?
    };

    for id in ids {
        delete_clip(pool, &id).await?;
    }
    Ok(())
}

pub async fn prune_clips(pool: &SqlitePool, retention_days: u32) -> Result<()> {
    let cutoff = (chrono::Utc::now() - chrono::Duration::days(retention_days as i64)).to_rfc3339();
    let ids: Vec<String> =
        sqlx::query_scalar("select id from clip_items where pinned = 0 and created_at < ?1")
            .bind(&cutoff)
            .fetch_all(pool)
            .await?;
    for id in ids {
        delete_clip(pool, &id).await?;
    }
    Ok(())
}

pub async fn count_clips(pool: &SqlitePool) -> Result<i64> {
    Ok(sqlx::query_scalar("select count(*) from clip_items")
        .fetch_one(pool)
        .await?)
}

// --------------------------------------------------------------------------
// snippets
// --------------------------------------------------------------------------

fn snippet_from_row(row: &sqlx::sqlite::SqliteRow) -> Snippet {
    Snippet {
        id: row.get("id"),
        title: row.get("title"),
        content: row.get("content"),
        category: row.get("category"),
        is_pinned: row.get::<i64, _>("is_pinned") != 0,
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        dirty: row.get::<i64, _>("dirty") != 0,
    }
}

pub async fn list_snippets(pool: &SqlitePool, search: &str) -> Result<Vec<Snippet>> {
    let trimmed = search.trim();
    let pattern = format!("%{}%", trimmed.to_lowercase());

    let rows = sqlx::query(
        "select id, title, content, category, is_pinned, created_at, updated_at, dirty
         from snippets
         where deleted = 0 and (?1 = '' or lower(title) like ?2 or lower(content) like ?2
               or lower(category) like ?2)
         order by is_pinned desc, updated_at desc
         limit 300",
    )
    .bind(trimmed)
    .bind(&pattern)
    .fetch_all(pool)
    .await?;

    Ok(rows.iter().map(snippet_from_row).collect())
}

pub async fn snippet_by_id(pool: &SqlitePool, id: &str) -> Result<Option<Snippet>> {
    let row = sqlx::query(
        "select id, title, content, category, is_pinned, created_at, updated_at, dirty
         from snippets where id = ?1 and deleted = 0",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.as_ref().map(snippet_from_row))
}

pub async fn insert_snippet(pool: &SqlitePool, snippet: &Snippet) -> Result<()> {
    let mut tx = pool.begin().await?;

    sqlx::query(
        "insert into snippets
            (id, title, content, category, is_pinned, created_at, updated_at, dirty, deleted)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, 0)
         on conflict(id) do update set
            title = excluded.title,
            content = excluded.content,
            category = excluded.category,
            is_pinned = excluded.is_pinned,
            updated_at = excluded.updated_at,
            dirty = 1,
            deleted = 0",
    )
    .bind(&snippet.id)
    .bind(&snippet.title)
    .bind(&snippet.content)
    .bind(&snippet.category)
    .bind(if snippet.is_pinned { 1 } else { 0 })
    .bind(&snippet.created_at)
    .bind(&snippet.updated_at)
    .execute(&mut *tx)
    .await?;

    let payload = json!({
        "id": snippet.id,
        "title": snippet.title,
        "content": snippet.content,
        "category": snippet.category,
        "is_pinned": snippet.is_pinned,
        "created_at": snippet.created_at,
        "updated_at": snippet.updated_at,
    });
    enqueue_with(&mut tx, "snippet", &snippet.id, "upsert", &payload).await?;

    tx.commit().await?;
    Ok(())
}

pub async fn delete_snippet(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("update snippets set deleted = 1, dirty = 1, updated_at = ?1 where id = ?2")
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(id)
        .execute(pool)
        .await?;
    enqueue(pool, "snippet", id, "delete", &json!({ "id": id })).await?;
    Ok(())
}

pub async fn mark_snippet_clean(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("update snippets set dirty = 0 where id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Merge a snippet pulled from Supabase. Local unsynced edits win.
pub async fn merge_remote_snippet(pool: &SqlitePool, snippet: &Snippet) -> Result<()> {
    sqlx::query(
        "insert into snippets
            (id, title, content, category, is_pinned, created_at, updated_at, dirty, deleted)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0)
         on conflict(id) do update set
            title = excluded.title,
            content = excluded.content,
            category = excluded.category,
            is_pinned = excluded.is_pinned,
            updated_at = excluded.updated_at,
            dirty = 0,
            deleted = 0
         where snippets.dirty = 0 and snippets.updated_at < excluded.updated_at",
    )
    .bind(&snippet.id)
    .bind(&snippet.title)
    .bind(&snippet.content)
    .bind(&snippet.category)
    .bind(if snippet.is_pinned { 1 } else { 0 })
    .bind(&snippet.created_at)
    .bind(&snippet.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn count_snippets(pool: &SqlitePool) -> Result<i64> {
    Ok(
        sqlx::query_scalar("select count(*) from snippets where deleted = 0")
            .fetch_one(pool)
            .await?,
    )
}

// --------------------------------------------------------------------------
// activity
// --------------------------------------------------------------------------

pub async fn add_activity(pool: &SqlitePool, app_name: &str, seconds: i64, date: &str) -> Result<()> {
    if seconds <= 0 {
        return Ok(());
    }

    let mut tx = pool.begin().await?;

    sqlx::query(
        "insert into activity (app_name, duration_seconds, synced_seconds, logged_date)
         values (?1, ?2, 0, ?3)
         on conflict(app_name, logged_date)
         do update set duration_seconds = duration_seconds + excluded.duration_seconds",
    )
    .bind(app_name)
    .bind(seconds)
    .bind(date)
    .execute(&mut *tx)
    .await?;

    let payload = json!({
        "p_app_name": app_name,
        "p_seconds": seconds,
        "p_date": date,
    });
    enqueue_with(&mut tx, "activity", app_name, "add", &payload).await?;

    tx.commit().await?;
    Ok(())
}

pub async fn today_activity(pool: &SqlitePool, date: &str) -> Result<Vec<ActivityRow>> {
    let rows = sqlx::query(
        "select app_name, duration_seconds, logged_date
         from activity where logged_date = ?1
         order by duration_seconds desc limit 100",
    )
    .bind(date)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .iter()
        .map(|row| ActivityRow {
            app_name: row.get("app_name"),
            duration_seconds: row.get("duration_seconds"),
            logged_date: row.get("logged_date"),
        })
        .collect())
}

pub async fn today_total(pool: &SqlitePool, date: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "select coalesce(sum(duration_seconds), 0) from activity where logged_date = ?1",
    )
    .bind(date)
    .fetch_one(pool)
    .await?)
}

pub async fn mark_activity_synced(
    pool: &SqlitePool,
    app_name: &str,
    date: &str,
    seconds: i64,
) -> Result<()> {
    sqlx::query(
        "update activity
         set synced_seconds = min(duration_seconds, synced_seconds + ?1)
         where app_name = ?2 and logged_date = ?3",
    )
    .bind(seconds)
    .bind(app_name)
    .bind(date)
    .execute(pool)
    .await?;
    Ok(())
}

// --------------------------------------------------------------------------
// outbox
// --------------------------------------------------------------------------

async fn enqueue_with(
    conn: &mut sqlx::SqliteConnection,
    entity: &str,
    entity_id: &str,
    op: &str,
    payload: &Value,
) -> Result<()> {
    sqlx::query(
        "insert into outbox (entity, entity_id, op, payload, created_at)
         values (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(entity)
    .bind(entity_id)
    .bind(op)
    .bind(payload.to_string())
    .bind(chrono::Utc::now().to_rfc3339())
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn enqueue(
    pool: &SqlitePool,
    entity: &str,
    entity_id: &str,
    op: &str,
    payload: &Value,
) -> Result<()> {
    let mut conn = pool.acquire().await?;
    enqueue_with(&mut conn, entity, entity_id, op, payload).await
}

pub async fn pending_count(pool: &SqlitePool) -> Result<i64> {
    Ok(sqlx::query_scalar("select count(*) from outbox")
        .fetch_one(pool)
        .await?)
}

pub async fn next_outbox(pool: &SqlitePool, limit: i64) -> Result<Vec<OutboxRow>> {
    let rows = sqlx::query(
        "select id, entity, entity_id, op, payload, attempts
         from outbox order by id asc limit ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .iter()
        .map(|row| {
            let raw: String = row.get("payload");
            OutboxRow {
                id: row.get("id"),
                entity: row.get("entity"),
                entity_id: row.get("entity_id"),
                op: row.get("op"),
                payload: serde_json::from_str(&raw).unwrap_or(Value::Null),
            }
        })
        .collect())
}

pub async fn outbox_done(pool: &SqlitePool, id: i64) -> Result<()> {
    sqlx::query("delete from outbox where id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn outbox_failed(pool: &SqlitePool, id: i64, error: &str) -> Result<()> {
    sqlx::query("update outbox set attempts = attempts + 1, last_error = ?1 where id = ?2")
        .bind(error)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
