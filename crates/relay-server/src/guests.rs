//! Joining with only a name. A guest is an ordinary member row with the
//! `guest` role and a password value that can never verify, so sessions,
//! encryption devices, voice and removal work exactly as for members.
use super::*;
use relay_protocol::{AuthRequest, GuestAccess, GuestJoinRequest, GuestKeepRequest, GUEST_ROLE};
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

/// Stored where a password hash would be. It is not a hash, so no password verifies.
pub(crate) const NO_PASSWORD: &str = "!guest-account-cannot-sign-in";
pub(crate) const KEEP_PLACE_FIRST: &str =
    "A guest must keep their place before getting a role.";
pub(crate) const NO_PASSWORD_YET: &str =
    "Guests have no password. A guest can keep their place by choosing one.";
/// Guests that may be active at once.
pub(crate) const MAX_GUESTS: u32 = 50;
/// An encrypted conversation supports 64 authorized members (`e2ee.rs`). A guest
/// is never what takes a server past that.
pub(crate) const MAX_MEMBERS_FOR_GUESTS: u32 = 64;

pub(crate) fn is_guest(db: &Connection, user_id: &str) -> ApiResult<bool> {
    Ok(db
        .query_row("SELECT role=?2 FROM users WHERE id=?1", params![user_id, GUEST_ROLE], |r| r.get(0))
        .optional()?
        .unwrap_or(false))
}

/// The name a guest shows: trimmed, 2 to 32 characters, nothing invisible or
/// direction-changing that could dress it up as another name.
pub(crate) fn valid_name(input: &str) -> ApiResult<String> {
    let name = input.trim();
    let length = name.chars().count();
    if !(2..=32).contains(&length)
        || name.chars().any(|c| c.is_control() || (invisible(c) && !matches!(c, '\u{fe00}'..='\u{fe0f}')))
    {
        return Err(bad("Use a name of 2 to 32 characters."));
    }
    Ok(name.to_owned())
}

/// Unicode's default-ignorable code points: drawn as nothing, so a name
/// holding one looks like the same name without it.
fn invisible(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}'
        | '\u{fff0}'..='\u{fff8}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0000}'..='\u{e0fff}')
}

/// The form two names are compared in: compatibility forms folded (NFKC),
/// invisible code points dropped, case ignored.
fn skeleton(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    name.trim().nfkc().filter(|c| !invisible(*c)).collect::<String>().to_lowercase()
}

/// Whether a member who has not been removed already uses this name, as a
/// username or as a display name, ignoring case.
pub(crate) fn name_in_use(db: &Connection, name: &str, except_user: Option<&str>) -> ApiResult<bool> {
    let wanted = skeleton(name);
    let mut query = db.prepare(
        "SELECT u.id,u.username,COALESCE(p.display_name,'') FROM users u JOIN membership m ON m.user_id=u.id LEFT JOIN user_profiles p ON p.user_id=u.id WHERE m.status!='removed'",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        if except_user == Some(id.as_str()) {
            continue;
        }
        for used in [row.get::<_, String>(1)?, row.get::<_, String>(2)?] {
            if !used.is_empty() && skeleton(&used) == wanted {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Letters a Nordic or western European name commonly has, written plainly.
fn plain_letters(c: char) -> Option<&'static str> {
    Some(match c {
        'æ' | 'ä' => "ae",
        'ø' | 'ö' | 'ó' | 'ò' | 'ô' => "o",
        'å' | 'á' | 'à' | 'â' => "a",
        'é' | 'è' | 'ê' | 'ë' => "e",
        'ü' | 'ú' | 'ù' | 'û' => "u",
        'í' | 'ì' | 'î' | 'ï' => "i",
        'ñ' => "n",
        'ç' => "c",
        'ß' => "ss",
        _ => return None,
    })
}

/// A sign-in name nobody types: the name in plain letters plus four digits.
/// The digits are always there, so a guest never holds the plain name that a
/// person may later want to register.
pub(crate) fn username_for(db: &Connection, name: &str) -> ApiResult<String> {
    let mut base = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            base.push(c);
        } else if let Some(plain) = plain_letters(c) {
            base.push_str(plain);
        } else if !base.ends_with('-') && !base.is_empty() {
            base.push('-');
        }
    }
    let mut base: String = base.trim_matches('-').chars().take(27).collect();
    base = base.trim_matches('-').to_owned();
    if base.len() < 2 {
        base = "guest".into();
    }
    for _ in 0..8 {
        let candidate = format!("{base}-{:04}", OsRng.next_u32() % 10_000);
        let taken: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE username=?1 COLLATE NOCASE)",
            [&candidate],
            |r| r.get(0),
        )?;
        if !taken {
            return Ok(candidate);
        }
    }
    Err(ApiError::new(StatusCode::CONFLICT, "Try again"))
}

fn active_guests(db: &Connection) -> rusqlite::Result<u32> {
    db.query_row(
        "SELECT COUNT(*) FROM users u JOIN membership m ON m.user_id=u.id WHERE u.role=?1 AND m.status='active'",
        [GUEST_ROLE],
        |r| r.get(0),
    )
}

/// `POST /api/guest`: a valid invitation and a name make a member without a
/// password. Every refusal happens before the invitation is spent.
pub(crate) async fn join(
    State(state): State<AppState>,
    Json(input): Json<GuestJoinRequest>,
) -> ApiResult<Json<Session>> {
    if input.invite.len() > 128 {
        return Err(bad("Invalid invitation"));
    }
    let name = valid_name(&input.name)?;
    let session = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        let first = tx.query_row("SELECT COUNT(*) FROM users", [], |r| r.get::<_, i64>(0))? == 0;
        if state.0.config.people || first {
            return Err(forbidden());
        }
        if !enabled(&tx) {
            return Err(ApiError::coded(
                StatusCode::FORBIDDEN,
                "guests_off",
                relay_protocol::GUESTS_OFF_MESSAGE,
            ));
        }
        // The invitation is checked before anything about names or seats, so
        // nobody without one learns who is here. It is spent only at the end.
        let invite = token_hash(input.invite.trim());
        let valid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM invites WHERE code_hash=?1 AND expires>?2 AND remaining_uses>0)",
            params![invite, now()],
            |r| r.get(0),
        )?;
        if !valid {
            return Err(forbidden());
        }
        if name_in_use(&tx, &name, None)? {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "That name is already in use here. Choose another.",
            ));
        }
        let members: u32 = tx.query_row(
            "SELECT COUNT(*) FROM membership WHERE status='active'",
            [],
            |r| r.get(0),
        )?;
        if active_guests(&tx)? >= MAX_GUESTS || members >= MAX_MEMBERS_FOR_GUESTS {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "This server has too many guests right now. Ask the owner, or join with an account.",
            ));
        }
        let redeemed = tx.execute(
            "UPDATE invites SET remaining_uses=remaining_uses-1 WHERE code_hash=?1 AND expires>?2 AND remaining_uses>0",
            params![invite, now()],
        )?;
        if redeemed == 0 {
            return Err(forbidden());
        }
        let user = User {
            id: id(),
            username: username_for(&tx, &name)?,
            role: GUEST_ROLE.into(),
            profile: Default::default(),
        };
        tx.execute(
            "INSERT INTO users VALUES(?1,?2,?3,?4)",
            params![user.id, user.username, NO_PASSWORD, user.role],
        )?;
        tx.execute("INSERT INTO membership(user_id) VALUES(?1)", [&user.id])?;
        tx.execute(
            "INSERT INTO user_profiles(user_id,display_name) VALUES(?1,?2)",
            params![user.id, name],
        )?;
        tx.execute(
            "INSERT INTO member_invitations(user_id,invite_id) VALUES(?1,?2)",
            params![user.id, invite],
        )?;
        server_settings::record_system_event(&tx, &user.id, "joined")?;
        let user = get_user(&tx, &user.id)?;
        let result = new_session(&tx, &state.0.seal, user)?;
        tx.commit()?;
        result
    };
    state.notify("members", None, Some(session.user.id.clone()), None);
    Ok(Json(session))
}

/// `POST /api/guest/keep`: the guest chooses a username and password and
/// becomes an ordinary member. Same id, same session, same encryption device.
pub(crate) async fn keep(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<GuestKeepRequest>,
) -> ApiResult<Json<User>> {
    let auth = state.auth(&headers)?;
    let username = input.username.trim().to_owned();
    let password = zeroize::Zeroizing::new(input.password);
    validate_auth(&AuthRequest {
        second_factor: None,
        initial_protection: None,
        username: username.clone(),
        password: password.to_string(),
        invite: String::new(),
    })?;
    password_policy::validate(&username, &password)?;
    if !plain_username(&username) {
        return Err(bad(
            "New usernames use a–z, 0–9, dots, dashes or underscores. Your display name can use any letters.",
        ));
    }
    {
        let db = lock(&state.0.db);
        if !is_guest(&db, &auth.user.id)? {
            return Err(forbidden());
        }
        if taken(&db, &username, &auth.user.id)? {
            return Err(username_taken());
        }
    }
    let permit = state.0.password_jobs.clone().try_acquire_owned().map_err(|_| {
        ApiError::new(StatusCode::TOO_MANY_REQUESTS, "Sign-in service is busy. Try again shortly")
    })?;
    let sealing = state.clone();
    let sealed_for = auth.user.id.clone();
    let hash = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        Argon2::default()
            .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|hash| sealing.0.seal.seal_password(&sealed_for, &hash.to_string()))
    })
    .await
    .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "Password hashing failed"))?
    .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "Password hashing failed"))?;
    let user = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        active_user(&tx, &auth.user.id)?;
        if !is_guest(&tx, &auth.user.id)? {
            return Err(forbidden());
        }
        if taken(&tx, &username, &auth.user.id)? {
            return Err(username_taken());
        }
        tx.execute(
            "UPDATE users SET username=?2,password_hash=?3,role='member' WHERE id=?1",
            params![auth.user.id, username, hash],
        )?;
        roles::audit(&tx, &auth.user.id, "guest.kept", &auth.user.id)?;
        let user = get_user(&tx, &auth.user.id)?;
        tx.commit()?;
        user
    };
    state.notify("members", None, Some(user.id.clone()), None);
    Ok(Json(user))
}

fn taken(db: &Connection, username: &str, own: &str) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM users WHERE username=?1 COLLATE NOCASE AND id!=?2)",
        params![username, own],
        |r| r.get(0),
    )
}

fn username_taken() -> ApiError {
    ApiError::new(StatusCode::CONFLICT, "Username is already taken")
}

/// A guest exists only through the saved login on its PC. Once its last
/// session has ended (30 days unused, the 180-day cap, sign-out, a restore or a
/// move to another host) nobody can ever be that guest again, so it leaves the
/// server and its devices drop out of the encryption directory.
pub(crate) fn expire(state: &AppState) -> ApiResult<Vec<String>> {
    let removed = {
        let mut db = lock(&state.0.db);
        let tx = db.transaction()?;
        let ids: Vec<String> = tx
            .prepare(
                "SELECT u.id FROM users u JOIN membership m ON m.user_id=u.id WHERE u.role=?1 AND m.status='active' AND NOT EXISTS(SELECT 1 FROM sessions s WHERE s.user_id=u.id AND s.expires>?2)",
            )?
            .query_map(params![GUEST_ROLE, now()], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for id in &ids {
            tx.execute("UPDATE membership SET status='removed' WHERE user_id=?1", [id])?;
            server_settings::record_system_event(&tx, id, "left")?;
        }
        tx.commit()?;
        ids
    };
    if !removed.is_empty() {
        // One guest's voice cleanup failing never keeps the others' removal
        // from being announced; the first error is reported afterward.
        let mut first_error = None;
        let db = lock(&state.0.db);
        for id in &removed {
            if let Err(error) = state.remove_voice(&db, id, None) {
                first_error.get_or_insert(error);
            }
        }
        drop(db);
        for id in &removed {
            state.notify("members", None, Some(id.clone()), None);
        }
        if let Some(error) = first_error {
            return Err(error);
        }
    }
    Ok(removed)
}
