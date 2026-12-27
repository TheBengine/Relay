//! The people area: sign-in, friends, blocks, DMs and groups, status,
//! profiles and personal settings. The translation is in
//! `relay_fluxer_bridge::people`; this file only sends what it plans to
//! Relay's core and answers the page when Relay replies.
//!
//! Relay's core runs commands on one connection at a time (the server the
//! person has open); `Core::on_server` switches it first when needed. A plan
//! that fans out over every server (status, sessions) only reaches the open
//! one, so it does not move the person to another server.

use super::{Area, Core, Outcome};
use crate::network::{AdminMethod, Command, CommandOrigin, ProfileAvatarChange, Update};
use relay_fluxer_bridge::engine::Ticket;
use relay_fluxer_bridge::ids::Kind;
use relay_fluxer_bridge::people::{
    self, auth, channels, presence, relationships, routes, users, AvatarChange, Local, Method,
    Plan, ProfileEdit, RelayCall, Then, View,
};
use relay_fluxer_bridge::world::OWN_USER_KEY;
use relay_fluxer_bridge::{Dispatch, Ids, Request, Response};
use relay_protocol::{Bootstrap, ProfileAppearance, User};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use zeroize::Zeroizing;

pub(super) const AREA: Area = Area {
    name: "people",
    rest,
    on_update,
    ready,
    op,
    invoke,
    tick,
    // This area answers friends and DMs. Relay has no conversation with
    // yourself, so Fluxer's "Personal notes" stays hidden.
    features: |features| {
        features.friends = true;
        features.direct_messages = true;
        features.personal_notes = false;
    },
    ..Area::NONE
};

/// A sign-in waiting for a second factor is dropped after this long.
const SECOND_FACTOR_MS: u64 = 5 * 60 * 1_000;
/// Calls nobody answered are forgotten after this long (the page already got
/// a 504 after 30 s).
const FORGET_MS: u64 = 2 * 60 * 1_000;
/// Fluxer's avatar picker allows large files; Relay takes a PNG up to 2 MiB.
const AVATAR_SIDE: u32 = 512;

thread_local! {
    /// The bridge runs on one thread, so the area's state lives with it.
    static STATE: RefCell<State> = RefCell::new(State::default());
}

#[derive(Default)]
struct State {
    local: Option<Local>,
    /// Request id of each call in flight: its group and server.
    calls: HashMap<u64, (u64, String)>,
    groups: HashMap<u64, Pending>,
    sign_in: Option<SignIn>,
    second_factor: HashMap<String, Attempt>,
    /// The lists the page was last told, for the diffs.
    seen: Option<Seen>,
    /// Relay's native notifications, made on the first `people.notify`.
    notifications: Option<crate::notifications::Notifications>,
    /// The page address behind each notification still on screen, newest last.
    notified: std::collections::VecDeque<(u64, String)>,
    next_notification: u64,
}

struct Seen {
    relationships: Vec<Value>,
    channels: Vec<Value>,
    presences: Vec<Value>,
    /// Group invitations, pushed to the Relay-only screen when they change.
    invitations: Vec<Value>,
}

/// Tell the page's Relay-only screen the current group invitations.
fn push_invitations(core: &Core, invitations: &[Value]) {
    core.deliver(&json!({
        "kind": "event",
        "topic": "people",
        "value": {"group_invitations": invitations},
    }));
}

enum Pending {
    Calls(Box<Calls>),
    /// `Command::SaveProfile`, and the banner call when the banner changed.
    Profile {
        ticket: Ticket,
        server_id: String,
        at_ms: u64,
        left: usize,
        error: Option<String>,
        /// The saved user, from `ProfileSaved`.
        user: Option<Box<User>>,
    },
}

struct Calls {
    /// `None` for gateway op 3, which has no answer.
    ticket: Option<Ticket>,
    left: usize,
    replies: Vec<(String, Value)>,
    then: Then,
    after: Vec<Dispatch>,
    error: Option<String>,
    /// The local file before the route changed it, restored on failure.
    before: Option<Local>,
    at_ms: u64,
}

/// A password sign-in or sign-up. The password stays in Rust, only while
/// Relay asks for a second factor.
struct Attempt {
    url: String,
    username: String,
    password: Zeroizing<String>,
    invite: String,
    register: bool,
    at_ms: u64,
}

struct SignIn {
    ticket: Ticket,
    request_id: u64,
    attempt: Attempt,
    /// The second-factor ticket this attempt answers, kept on a wrong code.
    second_factor: Option<String>,
}

fn with_state<T>(work: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|cell| work(&mut cell.borrow_mut()))
}

impl State {
    fn local(&mut self, core: &Core) -> &mut Local {
        self.local.get_or_insert_with(|| {
            let mut local = Local::open(core.data_dir()).unwrap_or_else(|error| {
                log_line!("bridge", "cannot read the people file: {error}");
                Local::default()
            });
            local.system_locale = Some(system_locale().into());
            local
        })
    }

    fn save_local(&self, core: &Core) {
        if let Some(local) = &self.local {
            if let Err(error) = local.save(core.data_dir()) {
                log_line!("bridge", "cannot save the people file: {error}");
            }
        }
    }
}

/// The person's "Reply mention preference" for a Fluxer guild id.
pub(super) fn reply_mention(core: &Core, guild: &str) -> u8 {
    with_state(|state| state.local(core).reply_mention(guild))
}

pub(super) fn set_reply_mention(core: &Core, guild: &str, flags: u8) {
    with_state(|state| {
        state.local(core).set_reply_mention(guild, flags);
        state.save_local(core);
    });
}

/// The window's language as Fluxer names it. Benjamin chose English for the
/// whole window whatever the PC's language, with a 24-hour clock and the day
/// before the month (12 Dec): British English gives exactly that. The
/// person's own pick in Settings still wins.
fn system_locale() -> &'static str {
    "en-GB"
}

/// The snowflake the person has on every server.
fn own_user(core: &mut Core) -> String {
    let now = core.now_ms();
    Ids::snowflake(core.ids(), Kind::User, OWN_USER_KEY, now)
}

/// Run `work` with a view over the core's servers and a copy of the local
/// file. The servers are copied because the id map and the servers both live
/// in the engine.
fn with_view<T>(core: &mut Core, local: &Local, work: impl FnOnce(&mut Core, &View) -> T) -> T {
    let servers: Vec<Bootstrap> = core.servers().to_vec();
    let view = View {
        servers: servers.iter().collect(),
        own_user: own_user(core),
        now_ms: core.now_ms(),
        local,
    };
    work(core, &view)
}

fn origin(core: &Core, server_id: &str) -> Option<CommandOrigin> {
    Some(CommandOrigin {
        url: core.server_url(server_id)?.to_owned(),
        server_id: server_id.to_owned(),
        user_id: core.server(server_id)?.user.id.clone(),
    })
}

fn admin_method(method: Method) -> AdminMethod {
    match method {
        Method::Get => AdminMethod::Get,
        Method::Post => AdminMethod::Post,
        Method::Put => AdminMethod::Put,
        Method::Patch => AdminMethod::Patch,
        Method::Delete => AdminMethod::Delete,
    }
}

fn relay_error(error: &str) -> Response {
    Response::error(400, "RELAY_REFUSED", error)
}

// REST

fn rest(core: &mut Core, request: &Request) -> Option<Outcome> {
    let plan = with_state(|state| {
        let before = state.local(core).clone();
        let mut local = before.clone();
        let plan = with_view(core, &before, |core, view| {
            routes::route(request, core.ids(), view, &mut local)
        })?;
        let changed = to_json(&local) != to_json(&before);
        state.local = Some(local);
        Some((plan, changed.then_some(before)))
    })?;
    let (plan, before) = plan;
    Some(carry_out(core, plan, before))
}

fn to_json(local: &Local) -> Value {
    serde_json::to_value(local).unwrap_or(Value::Null)
}

fn carry_out(core: &mut Core, plan: Plan, before: Option<Local>) -> Outcome {
    match plan {
        Plan::Now {
            response,
            dispatches,
            local_changed,
        } => {
            if local_changed || before.is_some() {
                with_state(|state| state.save_local(core));
            }
            for dispatch in dispatches {
                core.dispatch(dispatch);
            }
            Outcome::Now(response)
        }
        Plan::Relay { calls, then, after } => {
            let ticket = core.defer();
            start_calls(core, calls, then, after, Some(ticket), before);
            Outcome::Later(ticket)
        }
        Plan::SaveProfile(edit) => save_profile(core, *edit),
        Plan::SignIn {
            username,
            host,
            password,
            invite,
        } => sign_in(core, username, host, password, invite, false),
        Plan::Register {
            username,
            host,
            password,
            invite,
            // Relay's sign-up has no display name; the person sets it in the
            // profile afterwards.
            display_name: _,
        } => sign_in(core, username, host, password, invite, true),
        Plan::SecondFactor { ticket, code } => second_factor(core, &ticket, code),
        Plan::SignOut => Outcome::Now(match core.send(Command::Logout) {
            Ok(()) => {
                // The other saved servers stay connected, but the page must
                // not sign in with them until the person does.
                page_signed_out(true);
                Response::no_content()
            }
            Err(response) => response,
        }),
    }
}

/// Which of `calls` to send now: the ones for the open server, or else all
/// calls for the first server named (after a switch).
fn choose(active: Option<&str>, calls: Vec<RelayCall>) -> Vec<RelayCall> {
    if calls
        .iter()
        .any(|call| Some(call.server_id.as_str()) == active)
    {
        return calls
            .into_iter()
            .filter(|call| Some(call.server_id.as_str()) == active)
            .collect();
    }
    let Some(first) = calls.first().map(|call| call.server_id.clone()) else {
        return Vec::new();
    };
    calls
        .into_iter()
        .filter(|call| call.server_id == first)
        .collect()
}

fn start_calls(
    core: &mut Core,
    calls: Vec<RelayCall>,
    then: Then,
    after: Vec<Dispatch>,
    ticket: Option<Ticket>,
    before: Option<Local>,
) {
    // The password is changed where the Account page says.
    let shown = calls
        .iter()
        .any(|call| call.path == "/api/password")
        .then(|| super::relay_only::shown_community(core))
        .flatten();
    let calls = choose(shown.as_deref().or(core.active_server()), calls);
    if calls.is_empty() {
        if let Some(before) = before {
            with_state(|state| state.local = Some(before));
        }
        if let Some(ticket) = ticket {
            core.complete(
                ticket,
                Response::error(409, "RELAY_NOT_SIGNED_IN", "Relay is not signed in there."),
            );
        }
        return;
    }
    let group = core.request_id();
    let at_ms = core.now_ms();
    with_state(|state| {
        state.groups.insert(
            group,
            Pending::Calls(Box::new(Calls {
                ticket,
                left: calls.len(),
                replies: Vec::new(),
                then,
                after,
                error: None,
                before,
                at_ms,
            })),
        )
    });
    for call in calls {
        let request_id = core.request_id();
        with_state(|state| {
            state
                .calls
                .insert(request_id, (group, call.server_id.clone()))
        });
        send_call(core, request_id, &call);
    }
}

fn send_call(core: &mut Core, request_id: u64, call: &RelayCall) {
    let Some(origin) = origin(core, &call.server_id) else {
        return answered(
            core,
            request_id,
            Err("Relay is not signed in there.".into()),
        );
    };
    // Switches the core to that server first when another one is open.
    let sent = core.on_server(
        &call.server_id,
        Command::Admin {
            origin,
            method: admin_method(call.method),
            path: call.path.clone(),
            body: call.body.clone(),
            request_id,
        },
    );
    if let Err(response) = sent {
        let message = response.body["message"]
            .as_str()
            .unwrap_or("Relay is busy.")
            .to_owned();
        answered(core, request_id, Err(message));
    }
}

/// Relay answered one admin call of this area.
fn answered(core: &mut Core, request_id: u64, result: Result<Value, String>) {
    match INVOCATIONS.with(|map| map.borrow_mut().remove(&request_id)) {
        Some((id, _)) => invocation_done(core, id, result),
        None => call_done(core, request_id, result),
    }
}

/// One call of a group came back.
fn call_done(core: &mut Core, request_id: u64, result: Result<Value, String>) {
    let profile = with_state(|state| {
        let (group, _) = state.calls.get(&request_id)?;
        matches!(state.groups.get(group), Some(Pending::Profile { .. })).then_some(*group)
    });
    if let Some(group) = profile {
        with_state(|state| state.calls.remove(&request_id));
        return profile_step(core, group, result.map(|_| None));
    }
    let finished = with_state(|state| {
        let (group, server_id) = state.calls.remove(&request_id)?;
        let Some(Pending::Calls(calls)) = state.groups.get_mut(&group) else {
            return None;
        };
        match result {
            Ok(data) => calls.replies.push((server_id, data)),
            Err(error) => {
                calls.error.get_or_insert(error);
            }
        }
        calls.left = calls.left.saturating_sub(1);
        if calls.left > 0 {
            return None;
        }
        match state.groups.remove(&group) {
            Some(Pending::Calls(calls)) => Some(*calls),
            _ => None,
        }
    });
    if let Some(calls) = finished {
        finish(core, calls);
    }
}

fn finish(core: &mut Core, calls: Calls) {
    if let Some(error) = calls.error {
        if let Some(before) = calls.before {
            with_state(|state| state.local = Some(before));
        }
        if let Some(ticket) = calls.ticket {
            let response = match calls.then {
                Then::PasswordChanged { .. } => auth::password_error(&error),
                _ => relay_error(&error),
            };
            core.complete(ticket, response);
        }
        return;
    }
    if calls.before.is_some() {
        with_state(|state| state.save_local(core));
    }
    if let Then::PasswordChanged { password } = calls.then {
        let server_id = calls.replies.first().map(|(id, _)| id.clone());
        return sign_in_again(core, calls.ticket, server_id, password);
    }
    let local = with_state(|state| state.local(core).clone());
    let (response, mut dispatches) = with_view(core, &local, |core, view| match &calls.then {
        // The new lists arrive with the server's next snapshot.
        Then::Social | Then::NoContent => (Response::no_content(), Vec::new()),
        Then::Body(body) => (Response::ok(body.clone()), Vec::new()),
        Then::GroupCreated { name } => {
            let reply = calls
                .replies
                .first()
                .map(|(_, reply)| reply.clone())
                .unwrap_or(Value::Null);
            match routes::created_group(core.ids(), view, &reply, name) {
                Some(channel) => (
                    Response::ok(channel.clone()),
                    vec![Dispatch {
                        event: "CHANNEL_CREATE",
                        data: channel,
                    }],
                ),
                None => (Response::no_content(), Vec::new()),
            }
        }
        Then::GroupRenamed { channel_id, name } => {
            match routes::group_reply(core.ids(), view, channel_id, name) {
                Some(channel) => (
                    Response::ok(channel.clone()),
                    vec![Dispatch {
                        event: "CHANNEL_UPDATE",
                        data: channel,
                    }],
                ),
                None => (Response::no_content(), Vec::new()),
            }
        }
        Then::Sessions => (Response::ok(auth::sessions(&calls.replies)), Vec::new()),
        // Handled above: it goes on with a sign-in.
        Then::PasswordChanged { .. } => (Response::no_content(), Vec::new()),
    });
    if let Some(ticket) = calls.ticket {
        core.complete(ticket, response);
    }
    dispatches.extend(calls.after);
    for dispatch in dispatches {
        core.dispatch(dispatch);
    }
}

/// The password changed and with it Relay ended this session: sign in again
/// with the new one, which also answers the page.
fn sign_in_again(
    core: &mut Core,
    ticket: Option<Ticket>,
    server_id: Option<String>,
    password: String,
) {
    let password = Zeroizing::new(password);
    let Some(ticket) = ticket else { return };
    let account = server_id.and_then(|id| {
        let username = core.server(&id)?.user.username.clone();
        Some((core.server_url(&id)?.to_owned(), username))
    });
    let Some((url, username)) = account else {
        return core.complete(
            ticket,
            relay_error("Your password was changed. Sign in again with the new one."),
        );
    };
    let attempt = Attempt {
        url,
        username,
        password,
        invite: String::new(),
        register: false,
        at_ms: core.now_ms(),
    };
    send_attempt(core, ticket, attempt, None);
}

// Profile

fn save_profile(core: &mut Core, edit: ProfileEdit) -> Outcome {
    // Relay saves a profile per server; the open one gets it.
    let active = core.active_server().map(str::to_owned);
    let Some(server_id) = active.filter(|id| edit.servers.contains(id)) else {
        return Outcome::Now(Response::error(
            409,
            "RELAY_NOT_SIGNED_IN",
            "Open a Relay server before you change your profile.",
        ));
    };
    let (Some(origin), Some(current)) = (
        origin(core, &server_id),
        core.server(&server_id)
            .map(|server| server.user.profile.clone()),
    ) else {
        return Outcome::Now(Response::error(401, "UNAUTHORIZED", "Not signed in."));
    };
    let avatar = match edit.avatar {
        AvatarChange::Keep => ProfileAvatarChange::Keep,
        AvatarChange::Remove => ProfileAvatarChange::Remove,
        AvatarChange::Set(bytes) => match avatar_png(&bytes) {
            Some(png) => ProfileAvatarChange::Prepared(png),
            None => {
                return Outcome::Now(Response::error(
                    400,
                    "INVALID_FORM_BODY",
                    "Relay could not read that picture.",
                ))
            }
        },
    };
    // The banner is the person's `profile_banner` asset on that server.
    let user_id = core
        .server(&server_id)
        .map(|server| server.user.id.clone())
        .unwrap_or_default();
    let banner = match edit.banner {
        AvatarChange::Keep => None,
        AvatarChange::Remove => Some(RelayCall {
            server_id: server_id.clone(),
            method: Method::Delete,
            path: format!("/api/assets/profile_banner/{user_id}"),
            body: Value::Null,
        }),
        AvatarChange::Set(bytes) => match banner_png(&bytes) {
            Some(png) => {
                use base64::Engine;
                Some(RelayCall {
                    server_id: server_id.clone(),
                    method: Method::Put,
                    path: format!("/api/assets/profile_banner/{user_id}"),
                    body: json!({
                        "image_base64": base64::engine::general_purpose::STANDARD.encode(png),
                        "crop": null,
                    }),
                })
            }
            None => {
                return Outcome::Now(Response::error(
                    400,
                    "INVALID_FORM_BODY",
                    "Relay could not read that banner picture.",
                ))
            }
        },
    };
    let appearance = ProfileAppearance {
        pronouns: edit
            .pronouns
            .unwrap_or_else(|| current.appearance.pronouns.clone()),
        accent: edit.accent.unwrap_or(current.appearance.accent),
        ..current.appearance.clone()
    };
    let request_id = core.request_id();
    if let Err(response) = core.send(Command::SaveProfile {
        effect_settings: None,
        origin,
        display_name: edit.display_name.unwrap_or(current.display_name),
        bio: edit.bio.unwrap_or(current.bio),
        appearance: Some(appearance),
        avatar,
        request_id,
    }) {
        return Outcome::Now(response);
    }
    let ticket = core.defer();
    let at_ms = core.now_ms();
    with_state(|state| {
        state.groups.insert(
            request_id,
            Pending::Profile {
                ticket,
                server_id: server_id.clone(),
                at_ms,
                left: 1 + usize::from(banner.is_some()),
                error: None,
                user: None,
            },
        )
    });
    if let Some(call) = banner {
        let banner_request = core.request_id();
        with_state(|state| {
            state
                .calls
                .insert(banner_request, (request_id, server_id.clone()))
        });
        send_call(core, banner_request, &call);
    }
    Outcome::Later(ticket)
}

/// Relay's profile banner: a 1200 x 480 PNG, cut from the middle of the
/// picture like the egui crop does by default.
fn banner_png(bytes: &[u8]) -> Option<Vec<u8>> {
    const WIDTH: u32 = 1200;
    const HEIGHT: u32 = 480;
    let picture = image::load_from_memory(bytes).ok()?;
    let (width, height) = (picture.width(), picture.height());
    if width == 0 || height == 0 {
        return None;
    }
    // The largest 5:2 area in the middle.
    let (cut_width, cut_height) = if u64::from(width) * 2 >= u64::from(height) * 5 {
        ((height * 5 / 2).max(1), height)
    } else {
        (width, (width * 2 / 5).max(1))
    };
    let banner = picture
        .crop_imm(
            (width - cut_width) / 2,
            (height - cut_height) / 2,
            cut_width,
            cut_height,
        )
        .resize_exact(WIDTH, HEIGHT, image::imageops::FilterType::Lanczos3);
    let mut png = std::io::Cursor::new(Vec::new());
    banner
        .write_to(&mut png, image::ImageOutputFormat::Png)
        .ok()?;
    Some(png.into_inner())
}

/// Fluxer sends the picture as the person picked it. Relay wants a square
/// PNG of at most 2 MiB, like the egui crop produces.
fn avatar_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let picture = image::load_from_memory(bytes).ok()?;
    let side = picture.width().min(picture.height());
    if side == 0 {
        return None;
    }
    let square = picture.crop_imm(
        (picture.width() - side) / 2,
        (picture.height() - side) / 2,
        side,
        side,
    );
    let square = if side > AVATAR_SIDE {
        square.resize_exact(
            AVATAR_SIDE,
            AVATAR_SIDE,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        square
    };
    let mut png = std::io::Cursor::new(Vec::new());
    square
        .write_to(&mut png, image::ImageOutputFormat::Png)
        .ok()?;
    let png = png.into_inner();
    (png.len() <= 2 * 1024 * 1024).then_some(png)
}

fn profile_done(core: &mut Core, request_id: u64, result: Result<User, String>) {
    let known =
        with_state(|state| matches!(state.groups.get(&request_id), Some(Pending::Profile { .. })));
    if known {
        profile_step(core, request_id, result.map(Some));
    }
}

/// One part of a profile save came back; answer the page after the last.
fn profile_step(core: &mut Core, group: u64, result: Result<Option<User>, String>) {
    let finished = with_state(|state| {
        let Some(Pending::Profile {
            left, error, user, ..
        }) = state.groups.get_mut(&group)
        else {
            return None;
        };
        match result {
            Ok(Some(saved)) => *user = Some(Box::new(saved)),
            Ok(None) => {}
            Err(message) => {
                error.get_or_insert(message);
            }
        }
        *left = left.saturating_sub(1);
        if *left > 0 {
            return None;
        }
        match state.groups.remove(&group) {
            Some(Pending::Profile {
                ticket,
                server_id,
                error,
                user,
                ..
            }) => Some((ticket, server_id, error, user)),
            _ => None,
        }
    });
    let Some((ticket, server_id, error, user)) = finished else {
        return;
    };
    if let Some(error) = error {
        return core.complete(ticket, relay_error(&error));
    }
    let Some(mut server) = core.server(&server_id).cloned() else {
        return core.complete(ticket, Response::no_content());
    };
    // The server's next snapshot carries the same change.
    if let Some(user) = user {
        server.user = *user;
    }
    let local = with_state(|state| state.local(core).clone());
    let private = with_view(core, &local, |core, view| {
        users::private(core.ids(), view, &server, false)
    });
    core.complete(ticket, Response::ok(private.clone()));
    core.dispatch(Dispatch {
        event: "USER_UPDATE",
        data: private,
    });
}

// Sign-in

fn sign_in(
    core: &mut Core,
    username: String,
    host: Option<String>,
    password: String,
    invite: Option<String>,
    register: bool,
) -> Outcome {
    let password = Zeroizing::new(password);
    let active = core.active_server().map(str::to_owned);
    let url = host.or_else(|| {
        active
            .as_deref()
            .or_else(|| {
                core.servers()
                    .first()
                    .map(|server| server.server_id.as_str())
            })
            .and_then(|id| core.server_url(id))
            .map(str::to_owned)
            .or_else(|| {
                super::media::prefs_get::<String>("server").filter(|s| !s.trim().is_empty())
            })
            .or_else(|| {
                super::media::prefs_get::<Vec<crate::community::SavedCommunity>>("communities")
                    .unwrap_or_default()
                    .into_iter()
                    .find(|c| !c.url.trim().is_empty())
                    .map(|c| c.url)
            })
    });
    let Some(url) = url else {
        return Outcome::Now(Response::error(
            400,
            "INVALID_FORM_BODY",
            "Choose Sign in to a server to enter a server address.",
        ));
    };
    // The Relay-only start page signed in through Relay's core (Relay
    // account, join, sign in or host setup) and asks for that session: hand
    // out the page token only when an open server matches that account. The
    // marker never reaches a server, so it cannot count as a wrong password.
    if password.as_str() == auth::RELAY_SESSION {
        let matches_account = |server: &&Bootstrap| {
            !register
                && core
                    .server_url(&server.server_id)
                    .is_some_and(|open| same_server(open, &url))
                && server.user.username.eq_ignore_ascii_case(username.trim())
        };
        let open = active
            .as_deref()
            .and_then(|id| core.server(id))
            .filter(|server| matches_account(server))
            .or_else(|| core.servers().iter().find(|server| matches_account(server)))
            .cloned();
        return Outcome::Now(match open {
            Some(server) => signed_in(core, &server),
            None => auth::no_open_session(),
        });
    }
    let attempt = Attempt {
        url,
        username,
        password,
        invite: invite.unwrap_or_default(),
        register,
        at_ms: core.now_ms(),
    };
    let ticket = core.defer();
    send_attempt(core, ticket, attempt, None);
    Outcome::Later(ticket)
}

fn same_server(a: &str, b: &str) -> bool {
    let clean = |url: &str| url.trim().trim_end_matches('/').to_ascii_lowercase();
    clean(a) == clean(b)
}

fn send_attempt(
    core: &mut Core,
    ticket: Ticket,
    attempt: Attempt,
    second_factor: Option<(String, String)>,
) {
    let request_id = core.request_id();
    let (code, ticket_name) = match second_factor {
        Some((name, code)) => (Some(code), Some(name)),
        None => (None, None),
    };
    let sent = core.send(Command::Auth {
        authority: None,
        url: attempt.url.clone(),
        expected_server_id: None,
        request: relay_protocol::AuthRequest {
            second_factor: code,
            initial_protection: None,
            username: attempt.username.clone(),
            password: attempt.password.to_string(),
            invite: attempt.invite.clone(),
        },
        register: attempt.register,
        request_id,
    });
    if let Err(response) = sent {
        return core.complete(ticket, response);
    }
    with_state(|state| {
        // A newer sign-in replaces one still waiting; that one gets a 504.
        state.sign_in = Some(SignIn {
            ticket,
            request_id,
            attempt,
            second_factor: ticket_name,
        })
    });
}

fn second_factor(core: &mut Core, name: &str, code: String) -> Outcome {
    let now = core.now_ms();
    let attempt = with_state(|state| {
        state
            .second_factor
            .retain(|_, attempt| now.saturating_sub(attempt.at_ms) < SECOND_FACTOR_MS);
        state.second_factor.remove(name)
    });
    let Some(attempt) = attempt else {
        return Outcome::Now(Response::error(
            400,
            "INVALID_FORM_BODY",
            "This sign-in has expired. Start again.",
        ));
    };
    let ticket = core.defer();
    send_attempt(core, ticket, attempt, Some((name.to_owned(), code)));
    Outcome::Later(ticket)
}

fn page_signed_out(signed_out: bool) {
    let known =
        super::media::prefs_get::<bool>(super::relay_only::PAGE_SIGNED_OUT).unwrap_or(false);
    if known != signed_out {
        if let Err(error) = super::media::prefs_set(super::relay_only::PAGE_SIGNED_OUT, &signed_out)
        {
            log_line!(
                "bridge",
                "could not save that the window is signed in or out: {error}"
            );
        }
    }
}

fn signed_in(core: &mut Core, server: &Bootstrap) -> Response {
    page_signed_out(false);
    let local = with_state(|state| state.local(core).clone());
    let user = with_view(core, &local, |core, view| {
        users::private(core.ids(), view, server, false)
    });
    auth::token_response(core.page_token(), user)
}

fn sign_in_failed(core: &mut Core, request_id: u64, error: &str) -> bool {
    let Some(waiting) = with_state(|state| {
        if state.sign_in.as_ref()?.request_id == request_id {
            state.sign_in.take()
        } else {
            None
        }
    }) else {
        return false;
    };
    let SignIn {
        ticket,
        attempt,
        second_factor,
        ..
    } = waiting;
    if error == auth::AUTHENTICATOR_REQUIRED || error == auth::AUTHENTICATOR_INVALID {
        let name = second_factor.unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
        let response = if error == auth::AUTHENTICATOR_REQUIRED {
            auth::mfa_required(&name)
        } else {
            auth::sign_in_error(error)
        };
        let attempt = Attempt {
            at_ms: core.now_ms(),
            ..attempt
        };
        with_state(|state| state.second_factor.insert(name, attempt));
        core.complete(ticket, response);
    } else {
        let message = friendly_auth_error(error, attempt.register);
        core.complete(ticket, auth::sign_in_error(&message));
    }
    true
}

fn friendly_auth_error(error: &str, register: bool) -> String {
    let trimmed = error.trim();
    if trimmed == "Access denied" {
        return if register {
            "This server only lets people with an invitation create an account. If you already have an account, sign in.".into()
        } else {
            "Access denied. Check your username and password, or ask the server owner for help."
                .into()
        };
    }
    if trimmed.eq_ignore_ascii_case("Incorrect username or password") {
        return "Wrong username or password. Check for typos and try again, or choose Forgot your password?.".into();
    }
    if trimmed.contains("Cannot reach") || trimmed == crate::network::SERVER_TIMEOUT {
        return "Could not reach this server. Check the address, port and firewall, and make sure the server is running.".into();
    }
    trimmed.to_owned()
}

// Gateway

/// Keeps the conversation of a private call open (`channels::open_called`).
fn open_called(core: &mut Core) {
    let local = with_state(|state| state.local(core).clone());
    let mut after = local.clone();
    if with_view(core, &local, |_, view| {
        channels::open_called(view, &mut after)
    }) {
        with_state(|state| {
            state.local = Some(after);
            state.save_local(core);
        });
    }
}

fn ready(core: &mut Core, ready: &mut Value) {
    open_called(core);
    let local = with_state(|state| state.local(core).clone());
    let (seen, after) = with_view(core, &local, |core, view| {
        people::ready(core.ids(), view, ready);
        let seen = Seen {
            relationships: ready["relationships"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
            channels: ready["private_channels"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
            presences: ready["presences"].as_array().cloned().unwrap_or_default(),
            invitations: channels::invitations(core.ids(), view),
        };
        let mut after = view.local.clone();
        relationships::remember_since(core.ids(), view, &mut after, &seen.relationships);
        // What is new since the last run is told by the next `refresh`: the
        // page shows no notification for what READY holds.
        relationships::meet_servers(view, &mut after.told);
        (seen, after)
    });
    push_invitations(core, &seen.invitations);
    let changed = after != local;
    with_state(|state| {
        state.local = Some(after);
        state.seen = Some(seen);
        if changed {
            state.save_local(core);
        }
    });
}

fn op(core: &mut Core, op: u8, data: &Value) -> bool {
    // PRESENCE_UPDATE
    if op != 3 {
        return false;
    }
    let local = with_state(|state| state.local(core).clone());
    match with_view(core, &local, |_, view| routes::presence_update(data, view)) {
        Ok(calls) if !calls.is_empty() => {
            start_calls(core, calls, Then::NoContent, Vec::new(), None, None)
        }
        Ok(_) => {}
        Err(error) => log_line!("bridge", "status not sent: {error}"),
    }
    true
}

/// A server's snapshot changed: tell the page what changed in its lists.
fn refresh(core: &mut Core) {
    let Some(old) = with_state(|state| state.seen.take()) else {
        // Before READY the page learns everything from READY itself.
        return;
    };
    open_called(core);
    let local = with_state(|state| state.local(core).clone());
    let mut after = local.clone();
    // Without a window nobody would hear it; it is told when one is open.
    let page_open = core.engine().connections().next().is_some();
    let (new, news) = with_view(core, &local, |core, view| {
        let new = Seen {
            relationships: relationships::list(core.ids(), view),
            channels: channels::list(core.ids(), view),
            presences: presence::list(core.ids(), view),
            invitations: channels::invitations(core.ids(), view),
        };
        relationships::remember_since(core.ids(), view, &mut after, &new.relationships);
        let news = if page_open {
            relationships::news(core.ids(), view, &mut after.told)
        } else {
            Default::default()
        };
        (new, news)
    });
    if new.invitations != old.invitations {
        push_invitations(core, &new.invitations);
    }
    let mut dispatches = relationships::diff(&old.relationships, &new.relationships, &news);
    dispatches.extend(channels::diff(&old.channels, &new.channels));
    dispatches.extend(presence::diff(&old.presences, &new.presences));
    with_state(|state| {
        if after != local {
            state.local = Some(after);
            state.save_local(core);
        }
        state.seen = Some(new);
    });
    for dispatch in dispatches {
        core.dispatch(dispatch);
    }
}

fn on_update(core: &mut Core, update: &Update) {
    match update {
        Update::Connected { url, bootstrap, .. }
        | Update::AccountLoginComplete { url, bootstrap, .. } => {
            // Another server can open while a sign-in waits for its answer.
            let mine = |waiting: &mut SignIn| {
                let wanted = crate::community::normalize_url(&waiting.attempt.url);
                same_server(&wanted.unwrap_or_else(|_| waiting.attempt.url.clone()), url)
            };
            if let Some(waiting) = with_state(|state| state.sign_in.take_if(mine)) {
                let response = signed_in(core, bootstrap);
                core.complete(waiting.ticket, response);
            }
            refresh(core);
        }
        Update::Bootstrap(_) | Update::CommunityBootstrap { .. } => refresh(core),
        Update::AdminResult { request_id, data } => answered(core, *request_id, Ok(data.clone())),
        Update::RequestFailed { request_id, error } => {
            if !sign_in_failed(core, *request_id, error) {
                answered(core, *request_id, Err(error.clone()));
            }
        }
        Update::ProfileSaved {
            user, request_id, ..
        } => profile_done(core, *request_id, Ok(user.clone())),
        Update::ProfileSaveFailed {
            request_id, error, ..
        } => profile_done(core, *request_id, Err(error.clone())),
        _ => {}
    }
    forget_old(core.now_ms());
}

fn forget_old(now: u64) {
    let old = |at: u64| now.saturating_sub(at) > FORGET_MS;
    INVOCATIONS.with(|map| map.borrow_mut().retain(|_, (_, at)| !old(*at)));
    with_state(|state| {
        state.groups.retain(|_, pending| match pending {
            Pending::Calls(calls) => !old(calls.at_ms),
            Pending::Profile { at_ms, .. } => !old(*at_ms),
        });
        let groups = &state.groups;
        state
            .calls
            .retain(|_, (group, _)| groups.contains_key(group));
        if state
            .sign_in
            .as_ref()
            .is_some_and(|waiting| old(waiting.attempt.at_ms))
        {
            state.sign_in = None;
        }
        state
            .second_factor
            .retain(|_, attempt| now.saturating_sub(attempt.at_ms) < SECOND_FACTOR_MS);
    });
}

// Relay-only: group invitations (Fluxer has no such screen)

thread_local! {
    /// Admin request id to the page's invoke id.
    static INVOCATIONS: RefCell<HashMap<u64, (u64, u64)>> = RefCell::new(HashMap::new());
}

fn invoke(core: &mut Core, id: u64, method: &str, params: &Value) -> bool {
    match method {
        "people.groupInvitations" => {
            let local = with_state(|state| state.local(core).clone());
            let list = with_view(core, &local, |core, view| {
                channels::invitations(core.ids(), view)
            });
            core.deliver(&json!({"kind": "result", "id": id, "ok": true, "value": list}));
            true
        }
        "people.answerGroupInvitation" => {
            answer_invitation(core, id, params);
            true
        }
        "people.notify" => {
            let answer = match notify(core, params) {
                Ok(shown) => {
                    json!({"kind": "result", "id": id, "ok": true, "value": {"id": shown}})
                }
                Err((code, message)) => json!({
                    "kind": "result", "id": id, "ok": false,
                    "error": {"code": code, "message": message}
                }),
            };
            core.deliver(&answer);
            true
        }
        _ => false,
    }
}

fn answer_invitation(core: &mut Core, id: u64, params: &Value) {
    let refuse = |core: &mut Core, message: &str| {
        core.deliver(&json!({
            "kind": "result", "id": id, "ok": false,
            "error": {"code": "BAD_REQUEST", "message": message}
        }))
    };
    let accept = match params["accept"].as_bool() {
        Some(accept) => accept,
        None => return refuse(core, "Say whether to accept."),
    };
    let channel = params["channel_id"].as_str().unwrap_or_default();
    let Some(channel_id) = Ids::relay_id(&*core.ids(), Kind::GroupDm, channel) else {
        return refuse(core, "Unknown group.");
    };
    let Some(server_id) = core
        .servers()
        .iter()
        .find(|server| people::is_friends_service(server))
        .map(|server| server.server_id.clone())
    else {
        return refuse(core, "Sign in to your Relay account first.");
    };
    if channel_id.contains('/') {
        return refuse(core, "Unknown group.");
    }
    let action = if accept { "accept" } else { "decline" };
    let call = RelayCall {
        server_id: server_id.clone(),
        method: Method::Post,
        path: format!("/api/group-invitations/{channel_id}/{action}"),
        body: Value::Null,
    };
    let request_id = core.request_id();
    let at = core.now_ms();
    INVOCATIONS.with(|map| map.borrow_mut().insert(request_id, (id, at)));
    send_call(core, request_id, &call);
}

fn invocation_done(core: &mut Core, id: u64, result: Result<Value, String>) {
    core.deliver(&match result {
        Ok(_) => json!({"kind": "result", "id": id, "ok": true, "value": null}),
        Err(error) => json!({
            "kind": "result", "id": id, "ok": false,
            "error": {"code": "RELAY_REFUSED", "message": error}
        }),
    });
}

/// Notifications Relay keeps an address for. Windows shows at most eight.
const NOTIFIED_MAX: usize = 16;
/// The prefix of the stand-in target that names a page notification.
const NOTIFICATION_TARGET: &str = "fluxer-notification:";

/// Shows a notification the page decided on (Fluxer's own rules: the
/// person's notification settings, mutes, mentions, focus) as Relay's native
/// Windows notification. The page already shows this text, so nothing secret
/// passes here. `url` is the page address to open on a click.
fn notify(core: &mut Core, params: &Value) -> Result<String, (&'static str, &'static str)> {
    let Some((title, body, url)) = people::notification(
        params["title"].as_str().unwrap_or_default(),
        params["body"].as_str().unwrap_or_default(),
        params["url"].as_str(),
    ) else {
        return Err((
            "bad_request",
            "A notification needs a title and a page address.",
        ));
    };
    let Some(origin) = core.active_server().and_then(|id| origin(core, id)) else {
        return Err(("not_signed_in", "Relay is not signed in."));
    };
    let notifications = notifications(core);
    let id = with_state(|state| {
        state.next_notification += 1;
        let id = state.next_notification;
        state.notified.push_back((id, url));
        while state.notified.len() > NOTIFIED_MAX {
            state.notified.pop_front();
        }
        id
    });
    notifications
        .show(crate::notifications::Notification {
            title,
            body,
            origin,
            target: crate::network::Target::Channel(format!("{NOTIFICATION_TARGET}{id}")),
            guard: None,
            background_only: false,
        })
        .map_err(|_| ("failed", "Windows could not show this notification."))?;
    Ok(id.to_string())
}

/// Relay's notification sender, allowed to speak for the signed-in servers.
fn notifications(core: &Core) -> crate::notifications::Notifications {
    let mut notifications = with_state(|state| state.notifications.clone()).unwrap_or_else(|| {
        let made = crate::notifications::Notifications::new(core.repaint_context().clone());
        let wake = core.repaint_context().clone();
        made.set_click_wake(move || wake.request_repaint());
        with_state(|state| state.notifications = Some(made.clone()));
        made
    });
    let accounts = core
        .servers()
        .iter()
        .filter_map(|server| origin(core, &server.server_id))
        .collect();
    notifications.set_accounts(accounts);
    notifications
}

/// A click on one of the page's notifications opens its address.
fn tick(core: &mut Core) {
    let Some(notifications) = with_state(|state| state.notifications.clone()) else {
        return;
    };
    for click in notifications.clicked() {
        let crate::network::Target::Channel(target) = &click.target else {
            continue;
        };
        let Some(id) = target
            .strip_prefix(NOTIFICATION_TARGET)
            .and_then(|id| id.parse::<u64>().ok())
        else {
            continue;
        };
        let url = with_state(|state| {
            state
                .notified
                .iter()
                .find(|(shown, _)| *shown == id)
                .map(|(_, url)| url.clone())
        });
        let Some(url) = url else { continue };
        core.show_window();
        core.deliver(&json!({
            "kind": "event",
            "topic": "people",
            "value": {"notification_click": {"url": (!url.is_empty()).then_some(url)}},
        }));
    }
    while let Some(error) = notifications.take_error() {
        log_line!("bridge", "notifications: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relay_fluxer_bridge::engine::Effect;
    use relay_protocol::User;

    fn friends_service(friends: &[&str], outgoing: &[&str]) -> Bootstrap {
        let user = |id: &str| User {
            id: id.into(),
            username: id.into(),
            ..User::default()
        };
        let mut b = Bootstrap {
            server_id: "fs".into(),
            user: user("me"),
            capabilities: vec![people::FRIENDS_SERVICE.into()],
            ..Bootstrap::default()
        };
        b.members = friends.iter().chain(outgoing).map(|id| user(id)).collect();
        b.social.friends = friends.iter().map(|id| id.to_string()).collect();
        b.social.outgoing = outgoing.iter().map(|id| id.to_string()).collect();
        b
    }

    /// How many notifications the frames to the page cause.
    fn shown(core: &mut Core) -> usize {
        core.engine()
            .take_effects()
            .iter()
            .filter(|effect| matches!(effect, Effect::Frame { text, .. } if text.contains("RELATIONSHIP_ADD")))
            .count()
    }

    #[test]
    fn a_new_friend_is_announced_once_and_not_again_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let start = || {
            with_state(|state| *state = State::default());
            Core::for_test(dir.path(), friends_service(&["alex"], &["bo"]))
        };
        let mut core = start();
        ready(&mut core, &mut json!({}));
        let accepted = friends_service(&["alex", "bo"], &[]);
        core.engine().set_server(accepted.clone());
        refresh(&mut core);
        assert_eq!(shown(&mut core), 1);
        refresh(&mut core);
        assert_eq!(shown(&mut core), 0);
        drop(core);

        // After a restart the window is there before the server answers.
        let mut core = start();
        core.engine().remove_server("fs").unwrap();
        ready(&mut core, &mut json!({}));
        core.engine().set_server(accepted);
        refresh(&mut core);
        assert_eq!(shown(&mut core), 0);
    }
}
