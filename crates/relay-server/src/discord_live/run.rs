//! Keeps one Discord message per live call: posts it when the first person
//! joins, edits the count, deletes it after the room has been empty a while.
//! A failure ends the attempt for that call; nothing waits for an admin.
use super::rest::{Failure, Rest, Target};
use super::{payload, public_room, settings, voice_text, Payload};
use crate::{lock, now, random_token, token_hash, AppState};
use relay_protocol::discord::snowflake;
use relay_protocol::discord_live::{live_link, DiscordLiveSettings, LiveCarrier};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::Instant;

const RECORD: &str = "discord-live-message-v1";
const INVITE_LABEL: &str = "Discord live call";
const INVITE_USES: i64 = 25;
const INVITE_LIFE: u64 = 2 * 3600;
const INVITE_RENEW_BELOW: u64 = 3600;
const INVITE_AFTER_CALL: u64 = 30 * 60;

#[cfg(not(test))]
mod timing {
    use std::time::Duration;
    pub const GRACE: Duration = Duration::from_secs(60);
    pub const EDIT_GAP: Duration = Duration::from_secs(15);
    pub const TICK: Duration = Duration::from_secs(15);
    pub const RETRY: Duration = Duration::from_secs(2);
    pub const DELETE_GAP: Duration = Duration::from_secs(30);
}
#[cfg(test)]
mod timing {
    use std::time::Duration;
    pub const GRACE: Duration = Duration::from_millis(200);
    pub const EDIT_GAP: Duration = Duration::from_millis(200);
    pub const TICK: Duration = Duration::from_millis(200);
    pub const RETRY: Duration = Duration::from_millis(50);
    pub const DELETE_GAP: Duration = Duration::from_millis(50);
}
use timing::*;

/// What survives a crash: enough to delete the message and stop the code.
/// Never a token, a webhook URL or an invitation code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    carrier: LiveCarrier,
    target: u64,
    message: Option<u64>,
    invite: Option<String>,
    creating: bool,
}

fn status(state: &AppState, text: &'static str) {
    *lock(&state.0.discord_live_status) = text;
}

fn load_record(db: &Connection) -> Option<Record> {
    db.query_row("SELECT value FROM metadata WHERE key=?1", [RECORD], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .ok()
    .flatten()
    .and_then(|v| serde_json::from_str(&v).ok())
}

fn store_record(state: &AppState, record: Option<&Record>) {
    let db = lock(&state.0.db);
    let _ = match record {
        Some(r) => db.execute(
            "INSERT INTO metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![RECORD, serde_json::to_string(r).unwrap_or_default()],
        ),
        None => db.execute("DELETE FROM metadata WHERE key=?1", [RECORD]),
    };
}

/// The code keeps working a little after the call, for someone still installing.
fn cut_invite(state: &AppState, hash: Option<&str>) {
    if let Some(hash) = hash {
        let _ = lock(&state.0.db).execute(
            "UPDATE invites SET expires=MIN(expires,?1) WHERE code_hash=?2",
            params![now() + INVITE_AFTER_CALL, hash],
        );
    }
}

fn new_invite(state: &AppState) -> Option<(String, String)> {
    let code = random_token();
    let hash = token_hash(&code);
    lock(&state.0.db)
        .execute(
            "INSERT INTO invites(code_hash,expires,remaining_uses,label) VALUES(?1,?2,?3,?4)",
            params![hash, now() + INVITE_LIFE, INVITE_USES, INVITE_LABEL],
        )
        .ok()?;
    Some((code, hash))
}

struct Wanted {
    settings: DiscordLiveSettings,
    target: Target,
    key: (LiveCarrier, u64),
    count: usize,
    room_public: bool,
}

/// Ok(None): no carrier chosen. Err: a carrier is chosen but cannot be used.
fn wanted(state: &AppState) -> Result<Option<Wanted>, &'static str> {
    let db = lock(&state.0.db);
    let Ok(s) = settings(&db) else {
        return Err("connection_failed");
    };
    if s.carrier == LiveCarrier::Off || !s.valid() {
        return Ok(None);
    }
    let (target, key) = match s.carrier {
        LiveCarrier::Webhook => {
            let url = lock(&state.0.discord_live_secret)
                .current()
                .0
                .ok_or("needs_webhook")?;
            let key = (LiveCarrier::Webhook, url.id);
            (
                Target::Webhook {
                    id: url.id,
                    token: url.token.into(),
                },
                key,
            )
        }
        _ => {
            let token = lock(&state.0.discord_credential)
                .current()
                .0
                .ok_or("needs_bot")?;
            let bridge = crate::discord_bridge::settings(&db).map_err(|_| "needs_bot")?;
            let guild = snowflake(&bridge.guild_id).ok_or("needs_bot")?;
            let channel = bridge
                .status_channel_id
                .as_deref()
                .and_then(snowflake)
                .ok_or("needs_bot")?;
            (
                Target::Bot {
                    token,
                    channel,
                    guild,
                },
                (LiveCarrier::Bot, channel),
            )
        }
    };
    let room = s.room_id.clone().unwrap_or_default();
    let room_public = public_room(&db, &room).unwrap_or(false);
    let count = if room_public {
        crate::discord_bridge::call_count(state, &db, &room)
    } else {
        0
    };
    Ok(Some(Wanted {
        settings: s,
        target,
        key,
        count,
        room_public,
    }))
}

fn failure_status(carrier: LiveCarrier, f: Failure) -> &'static str {
    match (carrier, f) {
        (LiveCarrier::Webhook, Failure::Gone) => "webhook_gone",
        (_, Failure::Gone | Failure::Denied) => "needs_permission",
        (_, Failure::WrongChannel) => "wrong_channel",
        _ => "connection_failed",
    }
}

struct Call {
    target: Target,
    key: (LiveCarrier, u64),
    record: Record,
    code: Option<String>,
    last: Option<Payload>,
    sent: Instant,
    removed: bool,
    /// The bot's Discord voice channel for the status line, if chosen.
    voice_channel: Option<u64>,
    /// The last status text tried, so a refused one is not retried every tick.
    voice: Option<String>,
    voice_set: bool,
}

fn voice_state(state: &AppState, text: &'static str) {
    *lock(&state.0.discord_live_voice_status) = text;
}

/// Best effort: a missing permission never holds up the message itself.
async fn sync_voice(
    state: &AppState,
    rest: &Rest,
    c: &mut Call,
    s: &DiscordLiveSettings,
    count: usize,
) {
    let (Target::Bot { token, .. }, Some(channel)) = (&c.target, c.voice_channel) else {
        return;
    };
    let text = voice_text(s, count);
    if c.voice.as_deref() == Some(text.as_str()) {
        return;
    }
    let result = rest.voice_status(token, channel, Some(&text)).await;
    c.voice = Some(text);
    match result {
        Ok(()) => {
            c.voice_set = true;
            voice_state(state, "ok");
        }
        Err(Failure::Denied | Failure::Gone) => voice_state(state, "needs_permission"),
        Err(_) => voice_state(state, "failed"),
    }
}

impl Call {
    fn link(&self, s: &DiscordLiveSettings, server_id: &str) -> Option<String> {
        self.code
            .as_deref()
            .filter(|_| s.link_enabled)
            .map(|c| live_link(&s.link_server, server_id, c))
    }
}

fn server_id(state: &AppState) -> String {
    crate::server_id(&lock(&state.0.db)).unwrap_or_default()
}

/// Keeps the call's code usable while the call goes on.
fn keep_invite(state: &AppState, call: &mut Call, s: &DiscordLiveSettings) {
    if !s.link_enabled {
        // Switched off mid-call: the published code stops working too.
        if call.record.invite.is_some() {
            cut_invite(state, call.record.invite.as_deref());
            call.record.invite = None;
            call.code = None;
            store_record(state, Some(&call.record));
        }
        return;
    }
    let row: Option<(u64, i64)> = call.record.invite.as_deref().and_then(|hash| {
        lock(&state.0.db)
            .query_row(
                "SELECT expires, remaining_uses FROM invites WHERE code_hash=?1",
                [hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten()
    });
    match row {
        Some((expires, uses)) if uses > 0 && expires > now() => {
            if expires < now() + INVITE_RENEW_BELOW {
                let _ = lock(&state.0.db).execute(
                    "UPDATE invites SET expires=?1 WHERE code_hash=?2",
                    params![now() + INVITE_LIFE, call.record.invite.as_deref()],
                );
            }
        }
        _ => {
            cut_invite(state, call.record.invite.as_deref());
            if let Some((code, hash)) = new_invite(state) {
                call.code = Some(code);
                call.record.invite = Some(hash);
                store_record(state, Some(&call.record));
            }
        }
    }
}

enum Start {
    Posted(Box<Call>),
    Wait(Duration),
    Failed(&'static str),
}

async fn start_call(state: &AppState, rest: &Rest, w: &Wanted) -> Start {
    // An earlier message that could not be deleted goes first, so its record
    // is never overwritten and lost.
    if load_record(&lock(&state.0.db)).is_some() && recover(state, rest).await {
        return Start::Failed("maybe_left");
    }
    let mut record = Record {
        carrier: w.key.0,
        target: w.key.1,
        message: None,
        invite: None,
        creating: true,
    };
    let mut code = None;
    if w.settings.link_enabled {
        if let Some((c, hash)) = new_invite(state) {
            code = Some(c);
            record.invite = Some(hash);
        }
    }
    // Stored before any request, so a crash in between is cleaned up at start.
    store_record(state, Some(&record));
    let give_up = |state: &AppState, record: &Record| {
        cut_invite(state, record.invite.as_deref());
        store_record(state, None);
    };
    if let Err(f) = rest.check(&w.target).await {
        give_up(state, &record);
        return match f {
            Failure::Limited(d) => Start::Wait(d),
            f => Start::Failed(failure_status(w.key.0, f)),
        };
    }
    let link = code
        .as_deref()
        .map(|c| live_link(&w.settings.link_server, &server_id(state), c));
    let masked = matches!(w.target, Target::Webhook { .. });
    let p = payload(&w.settings, w.count, link.as_deref(), masked);
    let nonce: String = uuid::Uuid::new_v4().simple().to_string()[..20].into();
    let mut result = rest.create(&w.target, &p, &nonce).await;
    if result == Err(Failure::Unknown) && !masked {
        // Same nonce: Discord answers a repeat with the first message.
        tokio::time::sleep(RETRY).await;
        result = rest.create(&w.target, &p, &nonce).await;
    }
    match result {
        Ok(id) => {
            record.message = Some(id);
            record.creating = false;
            store_record(state, Some(&record));
            Start::Posted(Box::new(Call {
                target: w.target.clone(),
                key: w.key,
                record,
                code,
                last: Some(p),
                sent: Instant::now(),
                removed: false,
                voice_channel: matches!(w.target, Target::Bot { .. })
                    .then(|| {
                        w.settings
                            .voice_status_channel_id
                            .as_deref()
                            .and_then(snowflake)
                    })
                    .flatten(),
                voice: None,
                voice_set: false,
            }))
        }
        Err(f) => {
            give_up(state, &record);
            match f {
                Failure::Limited(d) => Start::Wait(d),
                // No answer: Discord may have posted it anyway, and Relay has
                // no ID to delete it with. Say so instead of posting again.
                Failure::Unknown => Start::Failed("maybe_left"),
                f => Start::Failed(failure_status(w.key.0, f)),
            }
        }
    }
}

async fn end_call(state: &AppState, rest: &Rest, call: Call, quick: bool) -> bool {
    let mut gone = true;
    if let Some(id) = call.record.message.filter(|_| !call.removed) {
        gone = false;
        for attempt in 0..if quick { 1 } else { 3 } {
            if attempt > 0 {
                tokio::select! {
                    _ = state.shutdown_requested() => break,
                    _ = tokio::time::sleep(DELETE_GAP) => {},
                }
            }
            let done = if quick {
                matches!(
                    tokio::time::timeout(Duration::from_secs(3), rest.delete(&call.target, id))
                        .await,
                    Ok(Ok(()))
                )
            } else {
                rest.delete(&call.target, id).await.is_ok()
            };
            if done {
                gone = true;
                break;
            }
        }
    }
    if let (true, Target::Bot { token, .. }, Some(channel)) =
        (call.voice_set, &call.target, call.voice_channel)
    {
        let _ = tokio::time::timeout(
            Duration::from_secs(3),
            rest.voice_status(token, channel, None),
        )
        .await;
    }
    cut_invite(state, call.record.invite.as_deref());
    if gone {
        store_record(state, None);
    } else {
        // Keep it, so a later call or the next start can still delete it.
        let left = Record {
            invite: None,
            creating: false,
            ..call.record
        };
        store_record(state, Some(&left));
    }
    gone
}

/// A record at start means the last run ended without cleaning up.
/// Returns true when a message may still be visible in Discord.
async fn recover(state: &AppState, rest: &Rest) -> bool {
    let Some(record) = load_record(&lock(&state.0.db)) else {
        return false;
    };
    cut_invite(state, record.invite.as_deref());
    let current = wanted(state).ok().flatten();
    let same_target = current
        .as_ref()
        .filter(|w| w.key == (record.carrier, record.target));
    let left = match (record.message, same_target) {
        // Interrupted between asking Discord to post and storing the answer.
        (None, _) => record.creating,
        (Some(id), Some(w)) => {
            let deleted = matches!(
                tokio::time::timeout(Duration::from_secs(5), rest.delete(&w.target, id)).await,
                Ok(Ok(()))
            );
            if !deleted {
                let kept = Record {
                    invite: None,
                    creating: false,
                    ..record
                };
                store_record(state, Some(&kept));
                status(state, "maybe_left");
                return true;
            }
            false
        }
        // The carrier or channel changed: Relay can no longer reach it.
        (Some(_), None) => true,
    };
    store_record(state, None);
    if left {
        status(state, "maybe_left");
    }
    left
}

pub(crate) async fn run(state: AppState) {
    let rest = Rest::new(&state);
    let mut changes = state.0.discord_changes.subscribe();
    let mut activity: Option<tokio::sync::watch::Receiver<u64>> = None;
    let mut call: Option<Call> = None;
    let mut blocked: Option<&'static str> = None;
    let mut not_before: Option<Instant> = None;
    let mut empty_since: Option<Instant> = None;
    let mut edit_due: Option<Instant>;
    if recover(&state, &rest).await {
        blocked = Some("maybe_left");
    }
    loop {
        #[cfg(test)]
        state
            .0
            .discord_live_passes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        changes.borrow_and_update();
        if let Some(rx) = activity.as_mut() {
            rx.borrow_and_update();
        }
        let wanted = wanted(&state);
        let chosen = !matches!(wanted, Ok(None));
        if chosen && activity.is_none() {
            activity = Some(state.0.discord_activity.subscribe());
        } else if !chosen {
            activity = None;
        }
        let usable = wanted.as_ref().ok().and_then(Option::as_ref);
        if !usable.is_some_and(|w| {
            w.key.0 == LiveCarrier::Bot && w.settings.voice_status_channel_id.is_some()
        }) {
            voice_state(&state, "off");
        }
        // A changed carrier or target, a removed carrier or a room that is no
        // longer public ends the call at once.
        if let Some(c) = call.take() {
            let keep = usable.is_some_and(|w| w.key == c.key && w.room_public);
            if keep {
                call = Some(c);
            } else {
                if !end_call(&state, &rest, c, false).await {
                    blocked = Some("maybe_left");
                }
                empty_since = None;
            }
        }
        let at = Instant::now();
        edit_due = None;
        match (&wanted, usable) {
            (Ok(None), _) => {
                blocked = None;
                status(&state, "off");
            }
            (Err(problem), _) => status(&state, problem),
            (Ok(Some(_)), Some(w)) if w.count > 0 => {
                empty_since = None;
                if not_before.is_some_and(|t| t > at) {
                } else if let Some(c) = call.as_mut() {
                    if !c.removed {
                        keep_invite(&state, c, &w.settings);
                        let link = c.link(&w.settings, &server_id(&state));
                        let masked = matches!(c.target, Target::Webhook { .. });
                        let p = payload(&w.settings, w.count, link.as_deref(), masked);
                        if c.last.as_ref() != Some(&p) && at >= c.sent + EDIT_GAP {
                            let result = rest
                                .edit(&c.target, c.record.message.unwrap_or_default(), &p)
                                .await;
                            // Failed or not, the next edit waits a full gap.
                            c.sent = Instant::now();
                            let done = result.is_ok();
                            match result {
                                Ok(()) => {
                                    c.last = Some(p);
                                    status(&state, "live");
                                    sync_voice(&state, &rest, c, &w.settings, w.count).await;
                                }
                                Err(Failure::Gone) => {
                                    c.removed = true;
                                    status(&state, "message_removed");
                                }
                                Err(Failure::Limited(d)) => not_before = Some(Instant::now() + d),
                                Err(f) => status(&state, failure_status(c.key.0, f)),
                            }
                            if !done && !c.removed {
                                edit_due = Some(c.sent + EDIT_GAP);
                            }
                        } else if c.last.as_ref() != Some(&p) {
                            edit_due = Some(c.sent + EDIT_GAP);
                        }
                    }
                } else if let Some(problem) = blocked {
                    status(&state, problem);
                } else {
                    match start_call(&state, &rest, w).await {
                        Start::Posted(mut c) => {
                            status(&state, "live");
                            sync_voice(&state, &rest, &mut c, &w.settings, w.count).await;
                            call = Some(*c);
                        }
                        Start::Wait(d) => not_before = Some(Instant::now() + d),
                        Start::Failed(problem) => {
                            blocked = Some(problem);
                            status(&state, problem);
                        }
                    }
                }
            }
            (Ok(Some(_)), _) => {
                if let Some(c) = call.take() {
                    let since = *empty_since.get_or_insert(at);
                    if at >= since + GRACE {
                        if !end_call(&state, &rest, c, false).await {
                            blocked = Some("maybe_left");
                        }
                        empty_since = None;
                    } else {
                        call = Some(c);
                    }
                }
                if call.is_none() {
                    // A failure stays visible, but the next call tries again,
                    // except against a webhook Discord says is gone.
                    if blocked != Some("webhook_gone") {
                        status(&state, blocked.take().unwrap_or("idle"));
                    } else {
                        status(&state, "webhook_gone");
                    }
                }
            }
        }
        let busy = call.is_some() || usable.is_some_and(|w| w.count > 0);
        let deadline = [
            busy.then(|| Instant::now() + TICK),
            empty_since.map(|t| t + GRACE),
            edit_due.filter(|t| *t > Instant::now()),
            not_before.filter(|t| *t > Instant::now()),
        ]
        .into_iter()
        .flatten()
        .min();
        tokio::select! {
            _ = state.shutdown_requested() => break,
            // A settings change retries a blocked setup, but never cuts a
            // rate-limit wait short.
            _ = changes.changed() => blocked = None,
            _ = async {
                match activity.as_mut() {
                    Some(rx) => { let _ = rx.changed().await; }
                    None => std::future::pending::<()>().await,
                }
            } => {}
            _ = async {
                match deadline {
                    Some(t) => tokio::time::sleep_until(t).await,
                    None => std::future::pending::<()>().await,
                }
            } => {}
        }
        if not_before.is_some_and(|t| t <= Instant::now()) {
            not_before = None;
        }
    }
    if let Some(c) = call.take() {
        end_call(&state, &rest, c, true).await;
    }
    status(&state, "off");
}
