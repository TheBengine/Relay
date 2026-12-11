//! Joining with only a name. A guest is an ordinary member row with the
//! `guest` role and a password value that can never verify, so sessions,
//! encryption devices, voice and removal work exactly as for members.
use super::*;
use relay_protocol::GuestAccess;
#[cfg(test)]
mod tests;

/// The owner's switch lives in `metadata`. Only the stored value `off` closes
/// the door; a server that never chose has guests on (Benjamin, 11 December 2026).
const ACCESS_KEY: &str = "guest_access";

pub(crate) fn enabled(db: &Connection) -> bool {
    stored(db).ok().flatten().as_deref() != Some("off")
}

fn stored(db: &Connection) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT value FROM metadata WHERE key=?1",
        [ACCESS_KEY],
        |r| r.get(0),
    )
    .optional()
}

fn store(db: &Connection, enabled: bool) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![ACCESS_KEY, if enabled { "on" } else { "off" }],
    )?;
    Ok(())
}

/// A restore of an older backup must not reopen a door the owner closed.
pub(crate) fn keep_closed(current: &Connection, restored: &Connection) -> rusqlite::Result<()> {
    let has_metadata: bool = current.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='metadata')",
        [],
        |r| r.get(0),
    )?;
    if has_metadata && stored(current)?.as_deref() == Some("off") {
        store(restored, false)?;
    }
    Ok(())
}

/// Whether the join form may offer "only a name". `join` enforces the rule.
pub(crate) fn offered(state: &AppState, db: &Connection) -> bool {
    !state.0.config.people
        && enabled(db)
        && db
            .query_row("SELECT EXISTS(SELECT 1 FROM users)", [], |r| r.get(0))
            .unwrap_or(false)
}

pub(crate) async fn get_access(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<GuestAccess>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    roles::require(&db, &auth.user.id, PERMISSION_ADMIN)?;
    Ok(Json(GuestAccess { enabled: enabled(&db) }))
}

pub(crate) async fn put_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<GuestAccess>,
) -> ApiResult<Json<GuestAccess>> {
    let auth = state.auth(&headers)?;
    {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        roles::require(&tx, &auth.user.id, PERMISSION_ADMIN)?;
        store(&tx, input.enabled)?;
        roles::audit(
            &tx,
            &auth.user.id,
            "server.guests",
            if input.enabled { "on" } else { "off" },
        )?;
        tx.commit()?;
    }
    state.notify("channels", None, None, None);
    Ok(Json(input))
}
