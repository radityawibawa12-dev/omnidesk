use chrono::Utc;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use crate::db_local;
use crate::error::{AppError, Result};
use crate::models::{AuthState, Snippet, SyncStatus, UploadResult};
use crate::settings::{self, Session, Settings};
use crate::state::AppState;

const BUCKET: &str = "omnidesk-uploads";

#[derive(Debug, Deserialize)]
struct AuthResponse {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
    user: AuthUser,
}

#[derive(Debug, Deserialize)]
struct AuthUser {
    id: String,
    #[serde(default)]
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RemoteSnippet {
    id: String,
    #[serde(default)]
    title: Option<String>,
    content: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    is_pinned: Option<bool>,
    created_at: String,
    #[serde(default)]
    updated_at: Option<String>,
}

fn endpoint(settings: &Settings) -> Result<String> {
    let base = settings.supabase_url.trim().trim_end_matches('/');
    if base.is_empty() || settings.anon_key.trim().is_empty() {
        return Err(AppError::msg(
            "Supabase is not configured. Add your project URL and anon key in Settings.",
        ));
    }
    Ok(base.to_string())
}

fn shorten(text: &str) -> String {
    let cleaned = text.trim();
    if cleaned.chars().count() > 300 {
        format!("{}…", cleaned.chars().take(300).collect::<String>())
    } else {
        cleaned.to_string()
    }
}

async fn error_from(response: reqwest::Response) -> AppError {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    let message = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|value| {
            ["msg", "message", "error_description", "error"]
                .iter()
                .find_map(|key| value.get(*key).and_then(Value::as_str).map(str::to_string))
        })
        .unwrap_or(body);
    AppError::msg(format!("Supabase {}: {}", status.as_u16(), shorten(&message)))
}

async fn ok_json(response: reqwest::Response) -> Result<Value> {
    if !response.status().is_success() {
        return Err(error_from(response).await);
    }
    let text = response.text().await?;
    if text.trim().is_empty() {
        Ok(Value::Null)
    } else {
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }
}

async fn ok_empty(response: reqwest::Response) -> Result<()> {
    if !response.status().is_success() {
        return Err(error_from(response).await);
    }
    Ok(())
}

fn to_session(auth: AuthResponse) -> Session {
    Session {
        access_token: auth.access_token,
        refresh_token: auth.refresh_token,
        expires_at: Utc::now().timestamp() + auth.expires_in,
        user_id: auth.user.id,
        email: auth.user.email.unwrap_or_default(),
    }
}

pub async fn sign_in(state: &AppState, email: &str, password: &str) -> Result<Session> {
    let settings = state.settings.read().await.clone();
    let base = endpoint(&settings)?;

    let response = state
        .http
        .post(format!("{base}/auth/v1/token"))
        .query(&[("grant_type", "password")])
        .header("apikey", &settings.anon_key)
        .json(&json!({ "email": email.trim(), "password": password }))
        .send()
        .await?;

    if !response.status().is_success() {
        return Err(error_from(response).await);
    }

    let auth: AuthResponse = response.json().await?;
    let session = to_session(auth);
    persist_session(state, &session).await?;
    Ok(session)
}

/// Sign-up may return a user without a session when email confirmation is on.
pub async fn sign_up(
    state: &AppState,
    email: &str,
    password: &str,
) -> Result<(AuthState, bool)> {
    let settings = state.settings.read().await.clone();
    let base = endpoint(&settings)?;

    let response = state
        .http
        .post(format!("{base}/auth/v1/signup"))
        .header("apikey", &settings.anon_key)
        .json(&json!({ "email": email.trim(), "password": password }))
        .send()
        .await?;

    if !response.status().is_success() {
        return Err(error_from(response).await);
    }

    let payload: Value = response.json().await?;
    if let Some(token) = payload.get("access_token").and_then(Value::as_str) {
        let session = Session {
            access_token: token.to_string(),
            refresh_token: payload
                .get("refresh_token")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            expires_at: Utc::now().timestamp()
                + payload.get("expires_in").and_then(Value::as_i64).unwrap_or(3600),
            user_id: payload
                .pointer("/user/id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            email: email.trim().to_string(),
        };
        persist_session(state, &session).await?;
        return Ok((auth_state(state).await, false));
    }

    Ok((AuthState::signed_out(), true))
}

async fn refresh_token(state: &AppState, refresh: &str) -> Result<Session> {
    let settings = state.settings.read().await.clone();
    let base = endpoint(&settings)?;

    let response = state
        .http
        .post(format!("{base}/auth/v1/token"))
        .query(&[("grant_type", "refresh_token")])
        .header("apikey", &settings.anon_key)
        .json(&json!({ "refresh_token": refresh }))
        .send()
        .await?;

    if !response.status().is_success() {
        // The refresh token is dead: force a clean sign-in instead of looping.
        sign_out(state).await?;
        return Err(AppError::msg("Session expired — please sign in again."));
    }

    let auth: AuthResponse = response.json().await?;
    let session = to_session(auth);
    persist_session(state, &session).await?;
    Ok(session)
}

async fn persist_session(state: &AppState, session: &Session) -> Result<()> {
    *state.session.write().await = Some(session.clone());
    settings::save_session(&state.paths, session)?;

    let mut settings = state.settings.write().await;
    if settings.email != session.email {
        settings.email = session.email.clone();
        let snapshot = settings.clone();
        drop(settings);
        let _ = snapshot.save(&state.pool).await;
    }
    Ok(())
}

pub async fn sign_out(state: &AppState) -> Result<()> {
    let settings = state.settings.read().await.clone();
    if settings.is_configured() {
        if let Some(session) = state.session.read().await.clone() {
            let _ = state
                .http
                .post(format!(
                    "{}/auth/v1/logout",
                    settings.supabase_url.trim_end_matches('/')
                ))
                .header("apikey", &settings.anon_key)
                .header("Authorization", format!("Bearer {}", session.access_token))
                .send()
                .await;
        }
    }

    *state.session.write().await = None;
    settings::clear_session(&state.paths);

    let mut status = state.sync.write().await;
    status.online = false;
    status.last_error = Some("Signed out".into());
    Ok(())
}

pub async fn auth_state(state: &AppState) -> AuthState {
    match state.session.read().await.clone() {
        Some(session) => AuthState {
            authenticated: !session.access_token.is_empty(),
            email: Some(session.email),
            user_id: Some(session.user_id),
            expires_at: Some(session.expires_at),
        },
        None => AuthState::signed_out(),
    }
}

async fn ensure_session(state: &AppState) -> Result<Option<Session>> {
    let current = state.session.read().await.clone();
    match current {
        None => Ok(None),
        Some(session) if session.is_expiring() => Ok(Some(refresh_token(state, &session.refresh_token).await?)),
        Some(session) => Ok(Some(session)),
    }
}

fn authed(
    state: &AppState,
    settings: &Settings,
    session: &Session,
    method: Method,
    path: &str,
) -> reqwest::RequestBuilder {
    state
        .http
        .request(method, format!("{}{}", endpoint_unchecked(settings), path))
        .header("apikey", &settings.anon_key)
        .header("Authorization", format!("Bearer {}", session.access_token))
}

fn endpoint_unchecked(settings: &Settings) -> String {
    settings.supabase_url.trim().trim_end_matches('/').to_string()
}

async fn emit_status(app: &AppHandle, state: &AppState, status: &SyncStatus) {
    *state.sync.write().await = status.clone();
    let _ = app.emit("sync://status", status);
}

async fn push_row(
    state: &AppState,
    settings: &Settings,
    session: &Session,
    row: &db_local::OutboxRow,
) -> Result<()> {
    match (row.entity.as_str(), row.op.as_str()) {
        ("clipboard", "insert") => {
            let response = authed(state, settings, session, Method::POST, "/rest/v1/clipboard_sync")
                .query(&[("on_conflict", "id")])
                .header("Prefer", "resolution=merge-duplicates,return=minimal")
                .json(&row.payload)
                .send()
                .await?;
            ok_empty(response).await?;
            sqlx::query("update clip_items set synced = 1 where id = ?1")
                .bind(&row.entity_id)
                .execute(&state.pool)
                .await?;
        }
        ("clipboard", "delete") => {
            let response = authed(state, settings, session, Method::DELETE, "/rest/v1/clipboard_sync")
                .query(&[("id", format!("eq.{}", row.entity_id))])
                .send()
                .await?;
            ok_empty(response).await?;
        }
        ("snippet", "upsert") => {
            let response = authed(state, settings, session, Method::POST, "/rest/v1/snippets")
                .query(&[("on_conflict", "id")])
                .header("Prefer", "resolution=merge-duplicates,return=minimal")
                .json(&row.payload)
                .send()
                .await?;
            ok_empty(response).await?;
            db_local::mark_snippet_clean(&state.pool, &row.entity_id).await?;
        }
        ("snippet", "delete") => {
            let response = authed(state, settings, session, Method::DELETE, "/rest/v1/snippets")
                .query(&[("id", format!("eq.{}", row.entity_id))])
                .send()
                .await?;
            ok_empty(response).await?;
            sqlx::query("update snippets set dirty = 0 where id = ?1")
                .bind(&row.entity_id)
                .execute(&state.pool)
                .await?;
        }
        ("activity", "add") => {
            let seconds = row.payload.get("p_seconds").and_then(Value::as_i64).unwrap_or(0);
            let date = row
                .payload
                .get("p_date")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let app_name = row
                .payload
                .get("p_app_name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();

            let response = authed(
                state,
                settings,
                session,
                Method::POST,
                "/rest/v1/rpc/omnidesk_log_activity",
            )
            .json(&row.payload)
            .send()
            .await?;
            ok_empty(response).await?;

            db_local::mark_activity_synced(&state.pool, &app_name, &date, seconds).await?;
        }
        _ => {
            return Err(AppError::msg(format!(
                "Unknown outbox operation: {}.{}",
                row.entity, row.op
            )))
        }
    }
    Ok(())
}

async fn pull_snippets(state: &AppState, settings: &Settings, session: &Session) -> Result<bool> {
    let cursor = db_local::kv_get(&state.pool, "snippets_pull_cursor")
        .await?
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string());

    let updated_filter = format!("gt.{cursor}");
    let response = authed(state, settings, session, Method::GET, "/rest/v1/snippets")
        .query(&[
            (
                "select",
                "id,title,content,category,is_pinned,created_at,updated_at".to_string(),
            ),
            ("updated_at", updated_filter),
            ("order", "updated_at.asc".to_string()),
            ("limit", "200".to_string()),
        ])
        .send()
        .await?;

    let payload = ok_json(response).await?;
    let remote: Vec<RemoteSnippet> = serde_json::from_value(payload).unwrap_or_default();

    let mut changed = false;
    let mut newest = cursor;
    for item in remote {
        let updated = item.updated_at.clone().unwrap_or_else(|| item.created_at.clone());
        if updated > newest {
            newest = updated.clone();
        }
        let snippet = Snippet {
            id: item.id,
            title: item.title.unwrap_or_default(),
            content: item.content,
            category: item.category.unwrap_or_else(|| "general".into()),
            is_pinned: item.is_pinned.unwrap_or(false),
            created_at: item.created_at,
            updated_at: updated,
            dirty: false,
        };
        db_local::merge_remote_snippet(&state.pool, &snippet).await?;
        changed = true;
    }

    if changed {
        db_local::kv_set(&state.pool, "snippets_pull_cursor", &newest).await?;
    }
    Ok(changed)
}

pub async fn sync_once(app: &AppHandle, state: &AppState) -> Result<SyncStatus> {
    let settings = state.settings.read().await.clone();
    let pending = db_local::pending_count(&state.pool).await?;

    let mut status = SyncStatus {
        pending,
        ..SyncStatus::default()
    };

    if !settings.sync_enabled || !settings.is_configured() {
        emit_status(app, state, &status).await;
        return Ok(status);
    }

    let session = match ensure_session(state).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            status.last_error = Some("Not signed in".into());
            emit_status(app, state, &status).await;
            return Ok(status);
        }
        Err(err) => {
            status.last_error = Some(err.to_string());
            emit_status(app, state, &status).await;
            return Ok(status);
        }
    };

    let mut error: Option<String> = None;
    let rows = db_local::next_outbox(&state.pool, 25).await?;
    for row in rows {
        match push_row(state, &settings, &session, &row).await {
            Ok(()) => {
                db_local::outbox_done(&state.pool, row.id).await?;
            }
            Err(err) => {
                let message = err.to_string();
                db_local::outbox_failed(&state.pool, row.id, &message).await?;
                error = Some(message);
                break;
            }
        }
    }

    if error.is_none() {
        status.online = true;
        match pull_snippets(state, &settings, &session).await {
            Ok(changed) => {
                if changed {
                    let _ = app.emit("snippets://changed", ());
                }
            }
            Err(err) => {
                log::warn!("snippet pull failed: {err}");
            }
        }
        status.last_sync = Some(Utc::now().to_rfc3339());
    }

    status.pending = db_local::pending_count(&state.pool).await?;
    status.last_error = error;

    emit_status(app, state, &status).await;
    Ok(status)
}

// --------------------------------------------------------------------------
// Storage
// --------------------------------------------------------------------------

fn sanitize_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('-');
        }
    }
    if out.is_empty() {
        out.push_str("file");
    }
    out.chars().take(80).collect()
}

pub fn mime_for(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" | "md" | "log" => "text/plain",
        "json" => "application/json",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

pub async fn upload_bytes(
    state: &AppState,
    bytes: Vec<u8>,
    filename: &str,
    mime: &str,
) -> Result<UploadResult> {
    let settings = state.settings.read().await.clone();
    let limit = settings.max_upload_mb.max(1) as u64 * 1024 * 1024;
    if bytes.len() as u64 > limit {
        return Err(AppError::msg(format!(
            "File is larger than the {} MB limit.",
            settings.max_upload_mb
        )));
    }

    let session = ensure_session(state)
        .await?
        .ok_or_else(|| AppError::msg("Sign in to upload files."))?;

    let safe = sanitize_filename(filename);
    let object_path = format!(
        "{}/{}-{}",
        session.user_id,
        Utc::now().timestamp_millis(),
        safe
    );

    let upload_url = format!(
        "{}/storage/v1/object/{}/{}",
        endpoint_unchecked(&settings),
        BUCKET,
        object_path
    );

    let response = state
        .http
        .post(upload_url)
        .header("apikey", &settings.anon_key)
        .header("Authorization", format!("Bearer {}", session.access_token))
        .header("Content-Type", mime)
        .header("x-upsert", "false")
        .body(bytes.clone())
        .send()
        .await?;
    ok_empty(response).await?;

    let sign_url = format!(
        "{}/storage/v1/object/sign/{}/{}",
        endpoint_unchecked(&settings),
        BUCKET,
        object_path
    );

    let response = state
        .http
        .post(sign_url)
        .header("apikey", &settings.anon_key)
        .header("Authorization", format!("Bearer {}", session.access_token))
        .json(&json!({ "expiresIn": 604_800 }))
        .send()
        .await?;

    let payload = ok_json(response).await?;
    let signed_path = payload
        .get("signedURL")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::msg("Storage did not return a signed URL."))?;
    let signed_url = format!(
        "{}/storage/v1{}",
        endpoint_unchecked(&settings),
        signed_path
    );

    Ok(UploadResult {
        path: object_path,
        signed_url,
        bytes: bytes.len() as u64,
    })
}

/// Copies the signed URL to the local clipboard (used by screenshot + drop).
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut clipboard = arboard::Clipboard::new()?;
    clipboard.set_text(text.to_string())?;
    Ok(())
}

// --------------------------------------------------------------------------
// Background worker
// --------------------------------------------------------------------------

pub fn spawn_sync_worker(app: AppHandle, state: AppState) {
    tauri::async_runtime::spawn(async move {
        // Small initial delay so the window paints before the first sync.
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;

        loop {
            if let Err(err) = sync_once(&app, &state).await {
                log::warn!("sync failed: {err}");
                let mut status = state.sync.write().await;
                status.last_error = Some(err.to_string());
            }
            tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        }
    });
}
