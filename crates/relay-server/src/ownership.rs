//! Who owns the community: one administrator nobody else can demote or remove.
//! Ownership says nothing about who hosts; that is moved by a handover.
use super::*;
#[cfg(test)]
mod tests;

const KEY: &str = "owner_id";
pub(super) const OWNER_PROTECTED: &str =
    "This person owns the community. Ownership must be transferred before their role or membership can change.";

/// The stored owner, or the longest-standing administrator of a community
/// from before owners were kept.
pub(super) fn current(db: &Connection) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT u.id FROM users u JOIN membership m ON m.user_id=u.id
         WHERE u.role='admin' AND m.status='active'
         ORDER BY u.id=(SELECT value FROM metadata WHERE key=?1) DESC, u.rowid LIMIT 1",
        [KEY],
        |r| r.get(0),
    )
    .optional()
}

pub(super) fn set(db: &Connection, user: &str) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![KEY, user],
    )?;
    Ok(())
}

pub(super) fn migrate(tx: &Connection) -> rusqlite::Result<()> {
    crate::replica::refresh_upload_metadata_triggers(tx)?;
    match current(tx)? {
        Some(owner) => set(tx, &owner),
        None => Ok(()),
    }
}

/// An older backup does not hand the community back to an earlier owner, as
/// long as the present one is an administrator in it.
pub(crate) fn keep(current_db: &Connection, restored: &Connection) -> rusqlite::Result<()> {
    let Some(owner) = current(current_db)? else {
        return Ok(());
    };
    let administrator: bool = restored.query_row(
        "SELECT EXISTS(SELECT 1 FROM users u JOIN membership m ON m.user_id=u.id
         WHERE u.id=?1 AND u.role='admin' AND m.status='active')",
        [&owner],
        |r| r.get(0),
    )?;
    if administrator {
        set(restored, &owner)?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Transfer {
    user_id: String,
}

/// The new owner becomes an administrator; the old one stays one. Nobody is
/// signed out.
pub(super) async fn transfer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Transfer>,
) -> ApiResult<Json<User>> {
    let auth = state.auth(&headers)?;
    if state.0.config.people {
        return Err(forbidden());
    }
    let user = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        if current(&tx)?.as_deref() != Some(auth.user.id.as_str()) {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "Only the owner can transfer the community",
            ));
        }
        if input.user_id == auth.user.id {
            return Err(bad("You already own this community"));
        }
        let target = tx
            .query_row(
                "SELECT u.role FROM users u JOIN membership m ON m.user_id=u.id WHERE u.id=?1 AND m.status='active'",
                [&input.user_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .ok_or_else(|| bad("Choose a member of this community"))?;
        if target == relay_protocol::GUEST_ROLE {
            return Err(bad("A guest can't own a community"));
        }
        tx.execute("UPDATE users SET role='admin' WHERE id=?1", [&input.user_id])?;
        set(&tx, &input.user_id)?;
        roles::audit(&tx, &auth.user.id, "owner.transferred", &input.user_id)?;
        let user = get_user(&tx, &input.user_id)?;
        tx.commit()?;
        user
    };
    state.notify("members", None, Some(user.id.clone()), None);
    Ok(Json(user))
}
