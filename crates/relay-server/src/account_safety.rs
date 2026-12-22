//! "Confirm it's you" before risky account actions, and "download my data".
//!
//! Confirmation is bound to one session and lasts a few minutes. It takes the
//! account password, plus an authenticator or recovery code when the account
//! has an authenticator. Sensitive handlers call `require_confirmation`, which
//! answers with the `confirmation_required` code so the app can ask and retry.
use super::*;
use serde_json::{json, Map, Value};
use std::io::{Seek, SeekFrom, Write};
use zeroize::Zeroizing;

/// How long one confirmation lasts.
pub(super) const CONFIRM_SECONDS: u64 = 5 * 60;
/// Wrong passwords or codes allowed per account in one window.
const FAILURES_ALLOWED: u32 = 5;
const FAILURE_WINDOW_SECONDS: u64 = 5 * 60;
/// One export is built at a time; it reads the database in small steps.
static EXPORTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
const EXPORT_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
static FAILURES: Mutex<Option<HashMap<String, (u32, u64)>>> = Mutex::new(None);

pub(super) fn confirmation_required() -> ApiError {
    ApiError::coded(
        StatusCode::FORBIDDEN,
        "confirmation_required",
        CONFIRMATION_REQUIRED,
    )
}

/// Accounts without a community password count a fresh sign-in as confirmation.
pub(super) const FRESH_SIGN_IN_SECONDS: u64 = 10 * 60;

/// Succeeds while this session confirmed the account recently.
pub(super) fn require_confirmation(db: &Connection, auth: &Auth) -> ApiResult<()> {
    let row: Option<(u64, u64, bool)> = db
        .query_row(
            "SELECT s.confirmed_until,s.created_at,u.password_hash=?3 FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=?1 AND s.user_id=?2",
            params![
                auth.token_hash,
                auth.user.id,
                account_identity::login::ACCOUNT_ONLY
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let current = now();
    match row {
        Some((until, _, _)) if until > current => Ok(()),
        Some((_, created, true)) => {
            if created > 0 && current.saturating_sub(created) < FRESH_SIGN_IN_SECONDS {
                Ok(())
            } else {
                Err(ApiError::coded(
                    StatusCode::FORBIDDEN,
                    "sign_in_again",
                    SIGN_IN_AGAIN_REQUIRED,
                ))
            }
        }
        _ => Err(confirmation_required()),
    }
}

fn too_many_failures(user: &str) -> bool {
    let mut guard = FAILURES.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    let current = now();
    map.retain(|_, (_, start)| current.saturating_sub(*start) < FAILURE_WINDOW_SECONDS);
    map.get(user)
        .is_some_and(|(count, _)| *count >= FAILURES_ALLOWED)
}
fn record_failure(user: &str) {
    let mut guard = FAILURES.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    let entry = map.entry(user.to_owned()).or_insert((0, now()));
    entry.0 = entry.0.saturating_add(1);
}
fn clear_failures(user: &str) {
    let mut guard = FAILURES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(map) = guard.as_mut() {
        map.remove(user);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ConfirmInput {
    #[serde(default)]
    password: Zeroizing<String>,
    /// A passkey signature instead of the password (and code).
    #[serde(default)]
    passkey: Option<passkeys::Assertion>,
    /// Authenticator or recovery code; required when the account has one.
    #[serde(default)]
    second_factor: Zeroizing<String>,
}

pub(super) async fn confirm(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ConfirmInput>,
) -> ApiResult<Json<Value>> {
    let auth = state.auth(&headers)?;
    if too_many_failures(&auth.user.id) {
        return Err(ApiError::cooldown(
            "confirm_attempts",
            "Too many attempts. Wait a few minutes and try again.",
            FAILURE_WINDOW_SECONDS * 1000,
            None,
        ));
    }
    if let Some(assertion) = &input.passkey {
        let until = now().saturating_add(CONFIRM_SECONDS);
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        if let Err(error) = passkeys::confirm_with(&tx, &auth, assertion) {
            record_failure(&auth.user.id);
            return Err(error);
        }
        tx.execute(
            "UPDATE sessions SET confirmed_until=?2 WHERE token_hash=?1",
            params![auth.token_hash, until],
        )?;
        tx.commit()?;
        clear_failures(&auth.user.id);
        return Ok(Json(json!({ "confirmed_until": until })));
    }
    let checked = async {
        let hash = authenticator::reauthenticate(&state, &auth.user.id, &input.password).await?;
        let proof = authenticator::prepare(
            &state,
            &auth.user.id,
            input.password.clone(),
            input.second_factor.trim(),
        )
        .await?;
        Ok::<_, ApiError>((hash, proof))
    }
    .await;
    let (hash, proof) = match checked {
        Ok(value) => value,
        Err(error) => {
            // A missing code is a prompt, not a wrong guess.
            if error.message != AUTHENTICATOR_REQUIRED {
                record_failure(&auth.user.id);
            }
            return Err(error);
        }
    };
    let until = now().saturating_add(CONFIRM_SECONDS);
    {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        authenticator::current_auth(&tx, &auth, &hash)?;
        authenticator::consume(&tx, &auth.user.id, proof.as_ref())?;
        tx.execute(
            "UPDATE sessions SET confirmed_until=?2 WHERE token_hash=?1",
            params![auth.token_hash, until],
        )?;
        tx.commit()?;
    }
    clear_failures(&auth.user.id);
    Ok(Json(json!({ "confirmed_until": until })))
}

// ---- Download my data ----

/// Each selected row as a JSON object keyed by column name. Blobs are left out.
fn rows(db: &Connection, sql: &str, args: &[&dyn rusqlite::ToSql]) -> ApiResult<Vec<Value>> {
    let mut query = db.prepare(sql)?;
    let names: Vec<String> = query.column_names().iter().map(|n| n.to_string()).collect();
    let mut result = Vec::new();
    let mut found = query.query(args)?;
    while let Some(row) = found.next()? {
        let mut object = Map::new();
        for (index, name) in names.iter().enumerate() {
            use rusqlite::types::ValueRef;
            let value = match row.get_ref(index)? {
                ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(n) => json!(n),
                ValueRef::Text(text) => json!(String::from_utf8_lossy(text)),
            };
            object.insert(name.clone(), value);
        }
        result.push(Value::Object(object));
    }
    Ok(result)
}

fn table_exists(db: &Connection, name: &str) -> ApiResult<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |r| r.get(0),
    )?)
}

/// A file name that is safe inside a ZIP on every system.
fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let cleaned = cleaned.trim_matches(|c| c == '.' || c == ' ').to_owned();
    if cleaned.is_empty() {
        "file".into()
    } else {
        cleaned
    }
}

const README: &str = "Your data from a Relay community
================================

This archive holds what this community's server stores about your account.

account.json        Your account, profile, roles and sign-in settings (no passwords or codes).
sessions.json       Signed-in sessions (no tokens).
devices.json        Your encryption devices (public parts only).
messages.json       Messages you wrote. Messages in protected (end-to-end encrypted)
                    channels can't be read by the server, so they are marked
                    \"encrypted\" without a body. The Relay app adds your readable
                    copies from this PC when you download your data from the app.
channels.json       Names of the channels your messages are in.
reactions.json      Reactions you added.
uploads.json        Files you uploaded; the files are in uploads/. Files sent in
                    protected channels stay encrypted.
relationships.json  Friends, friend requests and people you blocked.
reports.json        Reports you filed (not reports about you).
activity.json       Read positions, event interest and moderation actions you took.
";

struct Export {
    zip: zip::ZipWriter<std::fs::File>,
}
impl Export {
    fn add(&mut self, name: &str, bytes: &[u8]) -> ApiResult<()> {
        let options =
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        self.zip.start_file(name, options).map_err(|_| failed())?;
        self.zip.write_all(bytes).map_err(|_| failed())
    }
    fn json(&mut self, name: &str, value: &Value) -> ApiResult<()> {
        self.add(name, &serde_json::to_vec_pretty(value)?)
    }
}
fn failed() -> ApiError {
    ApiError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "The data export could not be written. Check the server's free disk space.",
    )
}

/// Build the archive in an unnamed temporary file next to the database.
fn build(state: &AppState, user: &str, token_hash: &str) -> ApiResult<std::fs::File> {
    let file = tempfile::tempfile_in(&state.0.data)
        .or_else(|_| tempfile::tempfile())
        .map_err(|_| failed())?;
    let mut out = Export {
        zip: zip::ZipWriter::new(file),
    };
    out.add("README.txt", README.as_bytes())?;
    let upload_ids: Vec<(String, String)>;
    {
        let db = lock(&state.0.db);
        let account = db.query_row(
            "SELECT u.id,u.username,u.role,m.status FROM users u JOIN membership m ON m.user_id=u.id WHERE u.id=?1",
            [user],
            |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "username": r.get::<_, String>(1)?,
                    "role": r.get::<_, String>(2)?,
                    "membership": r.get::<_, String>(3)?,
                }))
            },
        )?;
        let profile = rows(
            &db,
            "SELECT display_name,bio,appearance,version FROM user_profiles WHERE user_id=?1",
            &[&user],
        )?;
        let roles = rows(&db, "SELECT r.id,r.name FROM community_roles r JOIN member_roles m ON m.role_id=r.id WHERE m.user_id=?1", &[&user])?;
        let identity = if table_exists(&db, "linked_identities")? {
            rows(
                &db,
                "SELECT issuer,handle,verified_at FROM linked_identities WHERE user_id=?1",
                &[&user],
            )?
        } else {
            vec![]
        };
        let authenticator: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM authenticator_credentials WHERE user_id=?1)",
            [user],
            |r| r.get(0),
        )?;
        let timeout = rows(
            &db,
            "SELECT until_ms,reason,created_at FROM member_timeouts WHERE user_id=?1",
            &[&user],
        )?;
        out.json(
            "account.json",
            &json!({
                "exported_at": chrono::Utc::now().to_rfc3339(),
                "community": crate::server_settings::presentation(&db, &state.0.name)?.name,
                "account": account,
                "profile": profile.into_iter().next(),
                "roles": roles,
                "linked_account": identity.into_iter().next(),
                "authenticator_enabled": authenticator,
                "timeout": timeout.into_iter().next(),
            }),
        )?;
        let avatar: Option<Vec<u8>> = db
            .query_row(
                "SELECT avatar FROM user_profiles WHERE user_id=?1",
                [user],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        if let Some(avatar) = avatar {
            let extension = match image::guess_format(&avatar) {
                Ok(image::ImageFormat::Png) => "png",
                Ok(image::ImageFormat::Jpeg) => "jpg",
                Ok(image::ImageFormat::WebP) => "webp",
                _ => "bin",
            };
            out.add(&format!("avatar.{extension}"), &avatar)?;
        }

        let mut sessions = rows(&db, "SELECT token_hash,created_at,expires FROM sessions WHERE user_id=?1 ORDER BY created_at", &[&user])?;
        for session in &mut sessions {
            if let Some(object) = session.as_object_mut() {
                let current = object
                    .remove("token_hash")
                    .and_then(|v| v.as_str().map(|h| h == token_hash));
                object.insert("this_session".into(), json!(current.unwrap_or(false)));
            }
        }
        out.json("sessions.json", &json!(sessions))?;
        out.json(
            "devices.json",
            &json!(rows(
                &db,
                "SELECT device_id,identity,active FROM crypto_devices WHERE user_id=?1",
                &[&user]
            )?),
        )?;

        let mut messages = rows(&db, "SELECT id,channel_id,recipient_id,reply_to_id,created_at,edited_at,content FROM messages WHERE author_id=?1 ORDER BY created", &[&user])?;
        for message in &mut messages {
            if let Some(object) = message.as_object_mut() {
                let encrypted = object
                    .get("content")
                    .and_then(Value::as_str)
                    .is_some_and(e2ee::is_encrypted_content);
                if encrypted {
                    object.remove("content");
                }
                object.insert("encrypted".into(), json!(encrypted));
            }
        }
        out.json("messages.json", &json!(messages))?;
        out.json(
            "channels.json",
            &json!(rows(&db, "SELECT DISTINCT c.id,c.name,c.kind FROM channels c JOIN messages m ON m.channel_id=c.id WHERE m.author_id=?1", &[&user])?),
        )?;
        out.json(
            "reactions.json",
            &json!(rows(
                &db,
                "SELECT message_id,emoji FROM reactions WHERE user_id=?1",
                &[&user]
            )?),
        )?;
        out.json(
            "uploads.json",
            &json!(rows(&db, "SELECT id,message_id,name,mime,size,created FROM uploads WHERE owner_id=?1 ORDER BY created", &[&user])?),
        )?;
        let mut q = db.prepare("SELECT id,name FROM uploads WHERE owner_id=?1 ORDER BY created")?;
        upload_ids = q
            .query_map([user], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        drop(q);

        out.json(
            "relationships.json",
            &json!({
                "friends": rows(&db, "SELECT sender,recipient,accepted FROM friendships WHERE sender=?1 OR recipient=?1", &[&user])?,
                "blocked": rows(&db, "SELECT peer FROM user_blocks WHERE owner=?1", &[&user])?,
            }),
        )?;
        out.json(
            "reports.json",
            &json!(rows(&db, "SELECT id,reported_id,reason,evidence,created_at,resolved,message_id,message_copy FROM user_reports WHERE reporter_id=?1 ORDER BY created_at", &[&user])?),
        )?;
        out.json(
            "activity.json",
            &json!({
                "read_positions": rows(&db, "SELECT target_kind,target_id,last_read_sequence FROM read_states WHERE user_id=?1", &[&user])?,
                "event_interest": rows(&db, "SELECT event_id FROM event_interest WHERE user_id=?1", &[&user])?,
                "moderation_actions": rows(&db, "SELECT action,target_id,created_at FROM audit_log WHERE actor_id=?1 ORDER BY sequence", &[&user])?,
            }),
        )?;
    }
    // Files one at a time, so other requests aren't held up behind a large export.
    for (index, (upload_id, name)) in upload_ids.iter().enumerate() {
        let data: Option<Vec<u8>> = lock(&state.0.db)
            .query_row(
                "SELECT data FROM uploads WHERE id=?1 AND owner_id=?2",
                params![upload_id, user],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(data) = data {
            out.add(
                &format!("uploads/{:04}-{}", index + 1, safe_name(name)),
                &data,
            )?;
        }
    }
    let mut file = out.zip.finish().map_err(|_| failed())?;
    file.flush().map_err(|_| failed())?;
    file.seek(SeekFrom::Start(0)).map_err(|_| failed())?;
    Ok(file)
}

/// `GET /api/account/export`: a ZIP of what the server holds about the caller.
pub(super) async fn export(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let auth = state.auth(&headers)?;
    {
        // A guest has no password to confirm with, and their session is
        // already their only key: it reads everything the export holds.
        let db = lock(&state.0.db);
        if !crate::guests::is_guest(&db, &auth.user.id)? {
            require_confirmation(&db, &auth)?;
        }
    }
    // Most exports take well under a second, so wait for the one before it
    // instead of turning away the second person who asks.
    let permit = match tokio::time::timeout(EXPORT_WAIT, EXPORTS.acquire()).await {
        Ok(Ok(permit)) => permit,
        _ => {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "Another data download is being prepared. Try again in a minute.",
            ))
        }
    };
    let username = auth.user.username.clone();
    let worker_state = state.clone();
    let file = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        build(&worker_state, &auth.user.id, &auth.token_hash)
    })
    .await
    .map_err(|_| failed())??;
    let stream = tokio_util::io::ReaderStream::new(tokio::fs::File::from_std(file));
    let disposition = format!(
        "attachment; filename=\"relay-data-{}.zip\"",
        safe_name(&username).replace(' ', "_")
    );
    let mut response = Response::new(Body::from_stream(stream));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, "application/zip".parse().unwrap());
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    if let Ok(value) = disposition.parse() {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

#[cfg(test)]
mod tests;
