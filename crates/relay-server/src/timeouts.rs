//! Member timeouts. A moderator can stop a member from posting, reacting and
//! joining voice in community channels until a set time. Reading still works,
//! and direct messages and Friends groups are untouched: a timeout is about
//! this community's shared rooms, not about who may talk to whom privately.
use super::*;
use serde_json::{json, Value};

/// Longest timeout one action can set: 28 days.
pub(super) const MAX_MINUTES: u64 = 28 * 24 * 60;
const MAX_REASON_CHARS: usize = 500;
/// Permissions a timeout takes away while it lasts.
const BLOCKED: u32 = PERMISSION_SEND | PERMISSION_JOIN | PERMISSION_STREAM;

pub(super) fn migrate(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS member_timeouts(user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,until_ms INTEGER NOT NULL CHECK(until_ms>0),reason TEXT NOT NULL DEFAULT '',set_by TEXT NOT NULL REFERENCES users(id),created_at TEXT NOT NULL);",
    )
}

/// The end of the member's current timeout, if one is still running.
pub(super) fn active_until(db: &Connection, user_id: &str) -> ApiResult<Option<u64>> {
    Ok(db
        .query_row(
            "SELECT until_ms FROM member_timeouts WHERE user_id=?1 AND until_ms>?2",
            params![user_id, now_ms()],
            |r| r.get(0),
        )
        .optional()?)
}

fn timed_out(until_ms: u64) -> ApiError {
    ApiError {
        status: StatusCode::FORBIDDEN,
        message: "You are timed out in this community and can't post or join voice yet",
        cooldown: Some(Cooldown {
            code: "timed_out",
            retry_after_ms: until_ms.saturating_sub(now_ms()).max(1),
            channel_id: None,
        }),
        code: None,
    }
}

/// Called by `channel_access` for community channels. Reading is never blocked.
pub(super) fn check(db: &Connection, user_id: &str, permission: u32) -> ApiResult<()> {
    if permission & BLOCKED == 0 {
        return Ok(());
    }
    match active_until(db, user_id)? {
        Some(until) => Err(timed_out(until)),
        None => Ok(()),
    }
}

/// Moderators can time out members ranked below them. Administrators and
/// anyone who can manage members are never timed out: they could lift it.
fn require_target(db: &Connection, auth: &Auth, target: &str) -> ApiResult<()> {
    roles::require(db, &auth.user.id, PERMISSION_MEMBERS)?;
    active_user(db, target)?;
    if target == auth.user.id
        || get_user(db, target)?.role == "admin"
        || roles::has(db, target, PERMISSION_MEMBERS)
    {
        return Err(forbidden());
    }
    if auth.user.role != "admin" {
        roles::require_below(db, &auth.user.id, target)?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TimeoutInput {
    minutes: u64,
    #[serde(default)]
    reason: String,
}

fn view(db: &Connection, user_id: &str) -> ApiResult<Value> {
    let row = db
        .query_row(
            "SELECT until_ms,reason,set_by,created_at FROM member_timeouts WHERE user_id=?1 AND until_ms>?2",
            params![user_id, now_ms()],
            |r| {
                Ok(json!({
                    "until_ms": r.get::<_, u64>(0)?,
                    "reason": r.get::<_, String>(1)?,
                    "set_by": r.get::<_, String>(2)?,
                    "created_at": r.get::<_, String>(3)?,
                }))
            },
        )
        .optional()?;
    Ok(json!({ "user_id": user_id, "timeout": row }))
}

/// The member themself, or anyone who manages members, can see a timeout.
pub(super) async fn get_timeout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let auth = state.auth(&headers)?;
    let db = lock(&state.0.db);
    if id != auth.user.id {
        roles::require(&db, &auth.user.id, PERMISSION_MEMBERS)?;
    }
    get_user(&db, &id)?;
    Ok(Json(view(&db, &id)?))
}

pub(super) async fn set_timeout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<TimeoutInput>,
) -> ApiResult<Json<Value>> {
    let auth = state.auth(&headers)?;
    let reason = input.reason.trim().to_owned();
    if input.minutes == 0 || input.minutes > MAX_MINUTES {
        return Err(bad("A timeout lasts from 1 minute to 28 days"));
    }
    if reason.chars().count() > MAX_REASON_CHARS {
        return Err(bad("Keep the timeout reason under 500 characters"));
    }
    let result = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        require_target(&tx, &auth, &id)?;
        let until = now_ms().saturating_add(input.minutes * 60_000);
        tx.execute(
            "INSERT INTO member_timeouts(user_id,until_ms,reason,set_by,created_at) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(user_id) DO UPDATE SET until_ms=excluded.until_ms,reason=excluded.reason,set_by=excluded.set_by,created_at=excluded.created_at",
            params![id, until, reason, auth.user.id, chrono::Utc::now().to_rfc3339()],
        )?;
        roles::audit(&tx, &auth.user.id, "member.timeout", &id)?;
        tx.commit()?;
        view(&db, &id)?
    };
    // Leaving voice now: a timed-out member can't speak or share until it ends.
    state.remove_voice(&lock(&state.0.db), &id, None)?;
    state.notify("members", None, Some(id), None);
    Ok(Json(result))
}

pub(super) async fn clear_timeout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let auth = state.auth(&headers)?;
    {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        roles::require(&tx, &auth.user.id, PERMISSION_MEMBERS)?;
        if auth.user.role != "admin" {
            roles::require_below(&tx, &auth.user.id, &id)?;
        }
        if tx.execute("DELETE FROM member_timeouts WHERE user_id=?1", [&id])? > 0 {
            roles::audit(&tx, &auth.user.id, "member.timeout_lifted", &id)?;
        }
        tx.commit()?;
    }
    state.notify("members", None, Some(id.clone()), None);
    Ok(Json(json!({ "user_id": id, "timeout": null })))
}

#[cfg(test)]
mod tests;
