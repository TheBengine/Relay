//! The "Join a friend's server" flow (`flow.open {kind: "join"}`), the
//! relay-web form of the egui invitation steps (`onboarding_ui.rs`
//! friend_invitation_entry / friend_server_step / the account form). The
//! decisions are the egui ones, reused rather than copied: the invitation
//! parser, the route measuring job (`route_choice`), the server identity
//! check (`connection_setup`), and `Command::CheckServer`, then
//! `RememberNextLogins` + `Command::Auth`.
//!
//! The same dialog is the `password_reset` flow (`params.url` of a saved
//! community): it checks that server and opens on "Use a reset or recovery
//! code" (egui `password_reset_ui.rs`), which then signs in.
//!
//! Invitations over Tailscale start Relay's built-in private network (or use an
//! existing Tailscale installation), and passkey sign-in uses Windows Hello.

use super::super::super::{media, Core};
use crate::community::{normalize_url, SavedCommunity};
use crate::connection_setup::JoinFlow;
use crate::invitation::Invitation;
use crate::network::{Command, CommandOrigin, Update};
use crate::relay_web::panel::{Action, Block, Field, FlowView, Variant};
use crate::route_choice::{self, Capabilities, ConnectionPrefs, Job, Plan, Refused};
use relay_fluxer_bridge::relay_host::ApiError;
use relay_protocol::AuthRequest;
use serde_json::Value;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct PrivateState {
    pending: Option<mpsc::Receiver<Result<crate::embedded_network::Status, String>>>,
    result: Option<Result<crate::embedded_network::Status, String>>,
    last_poll: Option<Instant>,
    system_pending: Option<mpsc::Receiver<Result<crate::tailscale_connect::Status, String>>>,
    system_result: Option<Result<crate::tailscale_connect::Status, String>>,
}

impl PrivateState {
    fn start_embedded(&mut self, ctx: &eframe::egui::Context, connect: bool) {
        if self.pending.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        if connect {
            self.result = None;
        }
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let result = if connect {
                crate::embedded_network::connect()
            } else {
                crate::embedded_network::status()
            };
            let _ = sender.send(result);
            wake.request_repaint();
        });
    }

    fn check_system(&mut self, ctx: &eframe::egui::Context) {
        if self.system_pending.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.system_pending = Some(receiver);
        self.system_result = None;
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(crate::tailscale_connect::check());
            wake.request_repaint();
        });
    }

    fn auth_url(&self) -> Option<&str> {
        let Ok(status) = self.result.as_ref()? else {
            return None;
        };
        if status.phase != "needs_login" {
            return None;
        }
        status
            .auth_url
            .as_deref()
            .filter(|url| crate::embedded_network::valid_auth_url(url))
    }

    fn system_ready(&self) -> bool {
        matches!(&self.system_result, Some(Ok(status)) if status.address.is_some())
    }
}

pub(super) enum Step {
    /// Waiting for the invitation text.
    Paste,
    /// Several routes are being measured.
    Routing(Job),
    /// The chosen route was refused; it may be allowed once.
    Refused(Refused),
    /// The invitation needs a Tailscale private connection.
    Private(Box<PrivateState>),
    /// Checking the server's identity (`CheckServer`), or showing why not.
    Checking,
    /// Username and password.
    Account,
    /// The address is plain http:// to another machine: ask before the
    /// password goes out, as the egui "This connection is not encrypted".
    Cleartext,
    /// `Auth` was sent; waiting for `Connected` or `Error`.
    Signing,
}

pub(super) struct Join {
    pub(super) step: Step,
    pub(super) form: JoinFlow,
    /// The page has typed this much; the paste box keeps it.
    text: String,
    error: Option<String>,
    remember: bool,
    /// The server asked for an authenticator code.
    factor_required: bool,
    /// "Forgot your password?": a reset or recovery code and a new password
    /// instead of the password.
    resetting: bool,
    /// The first account on a server just created on this PC (the
    /// `host_setup` flow): no invitation to change, and the protection chosen
    /// there goes with the registration.
    own_server: bool,
    /// An older server of this PC opened again: its owner may have no
    /// password (made from the Relay account), so that button is offered.
    account_ok: bool,
    initial_protection: Option<relay_protocol::ProtectionLevel>,
    /// Signing in with the Relay account (browser confirmation) instead of
    /// a password; its progress is in `friends::account_login_status`.
    via_account: bool,
    /// The request id of the `Auth` or `GuestJoin` sent last: its failure
    /// comes back as `RequestFailed` with this id.
    auth_request: Option<u64>,
    /// "Join with only a name": the name people here will see.
    guest_name: String,
    /// "Use an account instead" on a server that welcomes guests.
    use_account: bool,
    server_credentials: bool,
    /// The plain-http question came from the only-a-name form.
    guest_pending: bool,
    /// The plain-http question came from the passkey sign-in button.
    passkey_pending: bool,
    /// Opened from "Sign in to a server" (server address first, not an invitation).
    direct_sign_in: bool,
    /// When the user typed an address without a scheme, try https:// first and
    /// fall back to this http:// address if https:// cannot connect.
    fallback_http: Option<String>,
    /// True once the fallback from https:// to http:// ran.
    tried_https: bool,
    /// Where the page goes once the dialog closes after joining: the new
    /// community, its channel when named, and `login` so the start page can
    /// finish signing in to the session the core already holds.
    pub(super) landing: Option<Value>,
}

fn parse_server_address(raw: &str) -> Result<(String, Option<String>), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter a server address or paste an invitation.".into());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("Enter a server address without spaces, or paste an invitation.".into());
    }
    let has_scheme = trimmed.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("http://"))
        || trimmed.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("https://"));
    if has_scheme {
        return normalize_url(trimmed).map(|url| (url, None));
    }
    // One word is no address people give each other. Trying it would only end
    // in "check your firewall" for somebody who pasted the wrong thing.
    if !trimmed.contains(['.', ':']) && !trimmed.eq_ignore_ascii_case("localhost") {
        return Err("That isn't a server address. It looks like myserver.example or 1.2.3.4:4580.".into());
    }
    let https = normalize_url(&format!("https://{trimmed}"))?;
    let http = normalize_url(&format!("http://{trimmed}")).ok();
    Ok((https, http))
}

fn connection_prefs() -> ConnectionPrefs {
    media::prefs_get::<ConnectionPrefs>("connection").unwrap_or_default()
}

/// `params.invitation`: a link opened from outside (deep link) fills the box.
pub(super) fn start(params: &Value) -> Join {
    let text = params.get("invitation").and_then(Value::as_str).unwrap_or_default().to_owned();
    let mut join = Join {
        step: Step::Paste,
        form: JoinFlow::default(),
        text: String::new(),
        error: None,
        remember: media::prefs_get::<bool>("remember_session").unwrap_or(true),
        factor_required: false,
        resetting: false,
        own_server: false,
        account_ok: false,
        initial_protection: None,
        via_account: false,
        auth_request: None,
        guest_name: String::new(),
        use_account: false,
        server_credentials: false,
        guest_pending: false,
        passkey_pending: false,
        direct_sign_in: false,
        fallback_http: None,
        tried_https: false,
        landing: None,
    };
    join.text = text;
    if let Some(name) = media::prefs_get::<String>("profile_name").filter(|n| !n.is_empty()) {
        join.guest_name = name.clone();
        join.form.username = name;
    }
    join
}

/// How Relay reached a server whose address was given without an invitation.
fn route_note(url: &str, tried_https: bool) -> Option<String> {
    let note = if crate::iroh_route::is_iroh(url) {
        // Its address begins with http://, but iroh encrypts all of it.
        "Connected over iroh (encrypted)."
    } else if url.starts_with("https://") {
        "Connected over HTTPS (encrypted)."
    } else if tried_https {
        "HTTPS was not available; connected over HTTP (not encrypted)."
    } else if url.starts_with("http://") {
        "Connected over HTTP (not encrypted)."
    } else {
        return None;
    };
    Some(note.into())
}

/// Someone who already goes by a name in another community need not type it again.
pub(super) fn with_known_name(core: &Core, mut join: Join) -> Join {
    if join.guest_name.is_empty() {
        if let Some((bootstrap, _)) = super::super::selected(core, None) {
            let user = &bootstrap.user;
            let shown = Some(user.profile.display_name.trim()).filter(|name| !name.is_empty()).unwrap_or(&user.username);
            join.guest_name = shown.to_owned();
            // A guest's user name ends in a number Relay made.
            join.form.username = if user.role == relay_protocol::GUEST_ROLE { shown } else { &user.username }.to_owned();
        }
    }
    join
}

/// `flow.open {kind: "password_reset", params: {url}}` for a saved community,
/// and `kind: "sign_in"` (`resetting` false) either for a saved community
/// (`params.url`) or from the start screen ("Sign in to a server", no `url`).
pub(super) fn start_saved(core: &mut Core, params: &Value, resetting: bool) -> Result<Join, ApiError> {
    let url = params
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty());
    let Some(url) = url else {
        if resetting {
            return Err(ApiError::field("url", "Which community?"));
        }
        let mut join = start(params);
        join.direct_sign_in = true;
        join.form.registering = false;
        return Ok(join);
    };
    let url = normalize_url(url).map_err(|error| ApiError::field("url", error))?;
    let saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    let entry = saved.iter().find(|s| normalize_url(&s.url).ok().as_deref() == Some(url.as_str()));
    let mut join = start(params);
    join.direct_sign_in = !resetting;
    join.form.url = url;
    join.form.registering = false;
    join.resetting = resetting;
    if let Some(entry) = entry {
        if !entry.username.is_empty() {
            join.form.username = entry.username.clone();
        }
        join.form.setup.saved_server_id = (!entry.server_id.is_empty()).then(|| entry.server_id.clone());
    }
    check(core, &mut join, false);
    Ok(join)
}

/// The account step for the server this PC just started (egui: LocalReady
/// fills the login form with the local address). `setup_required` is the
/// server's own answer: `Some(true)` means no account exists yet, so the
/// first one is registered (and becomes the owner).
pub(super) fn start_local(
    core: &mut Core,
    setup_required: Option<bool>,
    protection: relay_protocol::ProtectionLevel,
) -> Join {
    let mut join = start(&Value::Null);
    join.own_server = true;
    join.form.url = LOCAL_URL.into();
    join.form.registering = setup_required != Some(false);
    join.initial_protection = Some(protection);
    check(core, &mut join, false);
    join
}

/// Sign in to an older server of this PC that was just opened again (egui
/// `local_server_opened`: its saved username, never registering).
pub(super) fn start_opened(core: &mut Core, saved: &SavedCommunity) -> Join {
    let mut join = start(&Value::Null);
    join.own_server = true;
    join.account_ok = true;
    join.form.url = LOCAL_URL.into();
    join.form.registering = false;
    if !saved.username.is_empty() {
        join.form.username = saved.username.clone();
    }
    join.form.setup.saved_server_id = (!saved.server_id.is_empty()).then(|| saved.server_id.clone());
    check(core, &mut join, false);
    join
}

pub(super) const LOCAL_URL: &str = "http://127.0.0.1:4580";

/// The invitation that could not be used, when it also offers Tailscale: that
/// is tried only when the member asks for it.
fn tailscale_left(join: &Join) -> Option<&Invitation> {
    let invitation = match &join.step {
        Step::Refused(refused) => &refused.invitation,
        // Here the way that failed is the invitation's first address.
        Step::Checking => {
            join.form.setup.invitation.as_ref().filter(|i| !crate::invitation::private_address(&i.server))?
        }
        _ => return None,
    };
    route_choice::candidates(invitation)
        .iter()
        .any(|c| c.kind == route_choice::RouteKind::Tailscale)
        .then_some(invitation)
}

/// Starts measuring or deciding the route, as `start_joining_with_prefs`.
fn begin(core: &mut Core, join: &mut Join, invitation: Invitation, prefs: ConnectionPrefs) {
    join.error = None;
    join.form.setup.edited(&mut join.form.invite);
    let caps = Capabilities::current();
    let all = route_choice::candidates(&invitation);
    if matches!(route_choice::plan(&all, prefs.mode, caps), Plan::Probe(_)) {
        let wake = core.repaint_context().clone();
        join.step = Step::Routing(Job::start_for_login(invitation, prefs, caps, false, move || wake.request_repaint()));
        return;
    }
    // One route needs no measuring, so deciding does not touch the network.
    let prober = route_choice::HealthProber::for_invitation(&invitation);
    let outcome = route_choice::decide_for_login(&invitation, &prefs, caps, &prober, false);
    finish(core, join, invitation, outcome);
}

fn finish(core: &mut Core, join: &mut Join, original: Invitation, outcome: route_choice::Outcome) {
    match outcome.invitation {
        Ok(invitation) => adopt(core, join, invitation, Some(outcome.summary)),
        Err(message) => {
            join.step = Step::Refused(Refused {
                invitation: original,
                message,
                overridable: outcome.needs_consent,
                shared_account: false,
            });
        }
    }
}

/// `adopt_invitation`: the chosen route becomes the form's address.
fn adopt(core: &mut Core, join: &mut Join, invitation: Invitation, note: Option<String>) {
    if crate::iroh_route::is_iroh(&invitation.server) {
        if let Some(route) = &invitation.iroh {
            crate::iroh_route::register(&crate::iroh_route::SavedIroh::from_invitation(route));
        }
    }
    let private = crate::invitation::private_address(&invitation.server);
    join.form.url = invitation.server.clone();
    join.form.invite = invitation.code.clone();
    join.form.password.clear();
    join.form.registering = true;
    join.form.setup.invitation = Some(invitation);
    join.form.setup.route_note = note.filter(|n| !n.is_empty());
    if private {
        let mut state = Box::new(PrivateState::default());
        state.start_embedded(core.repaint_context(), true);
        join.step = Step::Private(state);
        return;
    }
    check(core, join, false);
}

/// `check_friend_server`.
fn check(core: &mut Core, join: &mut Join, retry: bool) {
    join.step = Step::Checking;
    join.error = None;
    let request_id = core.request_id();
    let state = &mut join.form.setup;
    match state.begin_check(&join.form.url, request_id, retry) {
        Ok(Some(url)) => {
            let command = Command::CheckServer {
                cancel: state.check_cancellation(),
                authority: state.invitation.as_ref().and_then(|i| i.authority.clone()),
                locator_invite: state.invitation.as_ref().filter(|i| i.authority.is_some()).map(|i| i.code.clone()),
                url: url.clone(),
                request_id,
            };
            if let Err(refused) = core.send(command) {
                let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.").to_owned();
                state.accept(&join.form.url, &url, request_id, Err(message));
            }
        }
        Ok(None) => {}
        Err(error) => state.result = Some(Err(error)),
    }
}

pub(super) fn input(join: &mut Join, field: &str, value: &Value) -> Result<(), ApiError> {
    let text = || value.as_str().map(str::to_owned).ok_or_else(|| ApiError::field(field, "Expected text."));
    match (field, &join.step) {
        ("invitation", Step::Paste) => join.text = text()?,
        ("username", Step::Account) => join.form.username = text()?,
        ("guest_name", Step::Account) => join.guest_name = text()?,
        ("password", Step::Account) => join.form.password = text()?,
        ("second_factor", Step::Account) => join.form.second_factor = text()?,
        ("reset_code", Step::Account) if join.resetting => join.form.reset_code = text()?,
        ("new_password", Step::Account) if join.resetting => join.form.new_password = text()?,
        ("remember", Step::Account) => {
            join.remember = value.as_bool().ok_or_else(|| ApiError::field(field, "Expected on or off."))?;
            media::prefs_set("remember_session", &join.remember).map_err(ApiError::failed)?;
        }
        _ => return Err(ApiError::field("field", "This step has no such field.")),
    }
    Ok(())
}

/// A button. Returns true when the dialog should close.
pub(super) fn action(core: &mut Core, join: &mut Join, action: &str) -> Result<bool, ApiError> {
    match (action, &join.step) {
        ("join", Step::Paste) => match Invitation::parse(&join.text) {
            Ok(invitation) => {
                join.fallback_http = None;
                join.tried_https = false;
                begin(core, join, invitation, connection_prefs());
            }
            // A server address (with or without http:// / https://): try HTTPS
            // first when no scheme was given, then fall back to HTTP with
            // plain-http consent before any password is sent.
            Err(invite_error) => match parse_server_address(&join.text) {
                Ok((url, fallback_http)) => {
                    join.form.setup.edited(&mut join.form.invite);
                    join.form.url = url;
                    join.fallback_http = fallback_http;
                    join.tried_https = false;
                    join.form.registering = false;
                    check(core, join, false);
                }
                Err(addr_error) => {
                    let one_word = !join.text.trim().contains(['.', ':', '/']);
                    join.error = Some(if join.direct_sign_in {
                        addr_error
                    } else if one_word {
                        "That isn't an invitation or a server address. Copy the whole link your friend sent you and paste it here.".into()
                    } else {
                        invite_error
                    });
                }
            },
        },
        ("cancel", Step::Routing(_)) | ("another", Step::Refused(_) | Step::Private(_) | Step::Checking | Step::Account) => {
            join.form.setup.edited(&mut join.form.invite);
            join.form.password.clear();
            join.form.url.clear();
            join.fallback_http = None;
            join.tried_https = false;
            join.error = None;
            join.step = Step::Paste;
        }
        ("tailscale_access", Step::Private(_)) => {
            if let Some(share) = join
                .form
                .setup
                .invitation
                .as_ref()
                .and_then(|i| i.network_share.as_deref())
                .filter(|url| crate::invitation::valid_share_url(url))
            {
                core.open_in_browser(share);
            }
        }
        ("tailscale_sign_in", Step::Private(state)) => {
            if let Some(auth) = state.auth_url().map(str::to_owned) {
                core.open_in_browser(&auth);
            }
        }
        ("retry_private", Step::Private(_)) => {
            join.error = None;
            let ctx = core.repaint_context().clone();
            if let Step::Private(state) = &mut join.step {
                state.start_embedded(&ctx, true);
            }
        }
        ("check_system_tailscale", Step::Private(_)) => {
            join.error = None;
            let ctx = core.repaint_context().clone();
            if let Step::Private(state) = &mut join.step {
                state.check_system(&ctx);
            }
        }
        ("use_system_tailscale", Step::Private(state)) if state.system_ready() => {
            check(core, join, false);
        }
        ("retry" | "allow_once", Step::Refused(_)) => {
            let Step::Refused(refused) = std::mem::replace(&mut join.step, Step::Paste) else { unreachable!() };
            let mut prefs = connection_prefs();
            if action == "allow_once" {
                if !refused.overridable {
                    join.step = Step::Refused(refused);
                    return Err(ApiError::field("action", "This connection cannot be allowed."));
                }
                // For this one invitation only; the setting itself is untouched.
                prefs.allow_plain_public_login = true;
            }
            begin(core, join, refused.invitation, prefs);
        }
        ("use_tailscale", Step::Refused(_) | Step::Checking) => {
            let Some(invitation) = tailscale_left(join).cloned() else {
                return Err(ApiError::field("action", "This invitation has no Tailscale connection."));
            };
            // For this one invitation only; the setting itself is untouched.
            let prefs = ConnectionPrefs { mode: route_choice::ConnectionMode::Tailscale, ..connection_prefs() };
            begin(core, join, invitation, prefs);
        }
        ("retry", Step::Checking) => check(core, join, true),
        ("switch_mode", Step::Account) => {
            join.form.registering = !join.form.registering;
            join.resetting = false;
            join.error = None;
            join.factor_required = false;
        }
        ("forgot", Step::Account) if !join.form.registering => {
            join.resetting = true;
            join.error = None;
        }
        ("back_to_sign_in", Step::Account) => {
            join.resetting = false;
            join.form.reset_code.clear();
            join.form.new_password.clear();
            join.error = None;
        }
        ("submit", Step::Account) => submit(core, join, false)?,
        ("passkey", Step::Account) if !join.form.registering && !join.resetting && crate::passkeys::available() => {
            submit_passkey(core, join, false)?;
        }
        ("guest_join", Step::Account) if only_a_name(join) => submit_guest(core, join, false)?,
        ("use_account", Step::Account) => {
            join.use_account = true;
            join.form.registering = true;
            join.error = None;
        }
        ("only_a_name", Step::Account) if guests_welcome(join) && !join.own_server => {
            join.use_account = false;
            join.error = None;
        }
        ("server_credentials", Step::Account) => {
            join.server_credentials = true;
            join.error = None;
        }
        ("relay_account", Step::Account) => with_account(core, join)?,
        ("cancel_account", Step::Signing) if join.via_account => {
            super::super::friends::cancel_account_login();
            join.via_account = false;
            join.step = Step::Account;
        }
        ("allow_plain", Step::Cleartext) => {
            join.step = Step::Account;
            if std::mem::take(&mut join.guest_pending) {
                submit_guest(core, join, true)?;
            } else if std::mem::take(&mut join.passkey_pending) {
                submit_passkey(core, join, true)?;
            } else {
                submit(core, join, true)?;
            }
        }
        ("cancel_plain", Step::Cleartext) => {
            join.guest_pending = false;
            join.passkey_pending = false;
            join.step = Step::Account;
            join.error = Some(crate::cleartext::DECLINED.into());
        }
        _ => return Err(ApiError::field("action", "This button is not part of this step.")),
    }
    Ok(false)
}

fn submit(core: &mut Core, join: &mut Join, allow_plain: bool) -> Result<(), ApiError> {
    if !join.form.setup.verified_for(&join.form.url) {
        return Err(ApiError::field("action", "Relay has not checked this server yet."));
    }
    if join.resetting {
        // As `password_reset_ui::ready`.
        let whole_code = join.form.reset_code.chars().filter(char::is_ascii_hexdigit).count() == 32;
        if join.form.username.trim().is_empty() || !whole_code || !(10..=256).contains(&join.form.new_password.len()) {
            join.error = Some("Fill in your username, the whole code and a new password of at least 10 characters.".into());
            return Ok(());
        }
    } else if join.form.username.trim().is_empty() || join.form.password.is_empty() {
        join.error = Some("Fill in a username and a password.".into());
        return Ok(());
    }
    let saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    let expected_server_id = match join.form.setup.expected_id_with_saved(&join.form.url, &saved) {
        Ok(id) => id,
        Err(error) => {
            join.error = Some(error);
            return Ok(());
        }
    };
    if !plain_http_allowed(core, join, allow_plain)? {
        return Ok(());
    }
    send(core, Command::RememberNextLogins { enabled: join.remember })?;
    if join.resetting {
        // The code and new password live only in the open form: cleared once accepted.
        send(core, Command::ResetPassword {
            url: join.form.url.trim().to_owned(),
            username: join.form.username.trim().to_owned(),
            code: join.form.reset_code.clone(),
            new_password: join.form.new_password.clone(),
        })?;
        join.error = None;
        join.step = Step::Signing;
        return Ok(());
    }
    let request_id = core.request_id();
    send(core, Command::Auth {
        authority: join.form.setup.invitation.as_ref().and_then(|i| i.authority.clone()),
        url: join.form.url.clone(),
        expected_server_id,
        request: AuthRequest {
            second_factor: (!join.form.registering && !join.form.second_factor.trim().is_empty())
                .then(|| join.form.second_factor.trim().to_owned()),
            // As egui: only for the first account of a server created here.
            initial_protection: join
                .initial_protection
                .filter(|_| join.form.registering && crate::local_host::is_local_url(&join.form.url)),
            username: join.form.username.trim().into(),
            password: join.form.password.clone(),
            invite: join.form.invite.trim().into(),
        },
        register: join.form.registering,
        request_id,
    })?;
    join.auth_request = Some(request_id);
    join.error = None;
    join.step = Step::Signing;
    Ok(())
}

fn send(core: &Core, command: Command) -> Result<(), ApiError> {
    core.send(command).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(relay_fluxer_bridge::relay_host::ErrorCode::Busy, message)
    })
}

/// The worker refuses a password or a guest join over plain http:// without
/// consent; the list is the one the egui window keeps (`unencrypted_ok`).
/// `false`: the question is now on screen.
fn plain_http_allowed(core: &Core, join: &mut Join, allow_plain: bool) -> Result<bool, ApiError> {
    if let Some(canonical) = crate::cleartext::needs_consent(&join.form.url) {
        let mut allowed: Vec<String> = media::prefs_get("unencrypted_ok").unwrap_or_default();
        if !allowed.contains(&canonical) {
            if !allow_plain {
                join.step = Step::Cleartext;
                return Ok(false);
            }
            allowed.push(canonical.clone());
            // Bounded: the oldest acknowledgement is asked again first.
            let extra = allowed.len().saturating_sub(64);
            allowed.drain(..extra);
            media::prefs_set("unencrypted_ok", &allowed).map_err(ApiError::failed)?;
        }
        send(core, Command::AllowUnencrypted { url: canonical })?;
    }
    Ok(true)
}

/// The checked server lets people join with only a name. The server asks a
/// guest for an invitation, so signing in by a server's address alone never
/// offers it: that path opens on the username and password.
fn guests_welcome(join: &Join) -> bool {
    !join.form.invite.trim().is_empty()
        && matches!(&join.form.setup.result, Some(Ok(server)) if server.guest_join)
}

/// A refused join by somebody who came with an invitation: the server takes
/// each one once and for a limited time, and says no more than "Access denied".
const INVITATION_REFUSED: &str = "This invitation has already been used or has expired. Ask your friend for a new one.";

/// Whether the account step shows the only-a-name form (egui `guest_join::Form`).
fn only_a_name(join: &Join) -> bool {
    !join.resetting
        && crate::guest_join::Form {
            offered: guests_welcome(join),
            relay_account: super::super::account::relay_account().is_some(),
            creating_server: join.own_server,
            use_account: join.use_account,
        }
        .only_a_name()
}

/// "Join" on the only-a-name form (egui `join_as_guest`).
fn submit_guest(core: &mut Core, join: &mut Join, allow_plain: bool) -> Result<(), ApiError> {
    if !join.form.setup.verified_for(&join.form.url) {
        return Err(ApiError::field("action", "Relay has not checked this server yet."));
    }
    let name = match crate::guest_join::valid_name(&join.guest_name) {
        Ok(name) => name,
        Err(error) => {
            join.error = Some(error.into());
            return Ok(());
        }
    };
    let saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    let expected_server_id = match join.form.setup.expected_id_with_saved(&join.form.url, &saved) {
        Ok(id) => id,
        Err(error) => {
            join.error = Some(error);
            return Ok(());
        }
    };
    if !plain_http_allowed(core, join, allow_plain)? {
        join.guest_pending = true;
        return Ok(());
    }
    // A guest has no password, so a login Relay forgot is a place lost.
    send(core, Command::RememberNextLogins { enabled: true })?;
    let request_id = core.request_id();
    send(core, Command::GuestJoin {
        authority: join.form.setup.invitation.as_ref().and_then(|i| i.authority.clone()),
        url: join.form.url.trim().to_owned(),
        expected_server_id,
        name,
        invite: join.form.invite.trim().into(),
        request_id,
    })?;
    join.auth_request = Some(request_id);
    join.error = None;
    join.step = Step::Signing;
    Ok(())
}

/// "Sign in with a passkey" (Windows Hello).
fn submit_passkey(core: &mut Core, join: &mut Join, allow_plain: bool) -> Result<(), ApiError> {
    if !join.form.setup.verified_for(&join.form.url) {
        return Err(ApiError::field("action", "Relay has not checked this server yet."));
    }
    if !plain_http_allowed(core, join, allow_plain)? {
        join.passkey_pending = true;
        return Ok(());
    }
    send(core, Command::RememberNextLogins { enabled: join.remember })?;
    send(core, Command::PasskeySignIn { url: join.form.url.trim().to_owned() })?;
    join.error = None;
    join.step = Step::Signing;
    Ok(())
}

/// "Continue with my Relay account" (egui `relay_server_account_form`):
/// the same checked server, and the invitation's code for a new member.
fn with_account(core: &mut Core, join: &mut Join) -> Result<(), ApiError> {
    if !join.form.setup.verified_for(&join.form.url) {
        return Err(ApiError::field("action", "Relay has not checked this server yet."));
    }
    let url = crate::community::account_destination(&join.form.url).map_err(|error| ApiError::field("action", error))?;
    let saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    let expected = join.form.setup.expected_id_with_saved(&join.form.url, &saved).map_err(|error| ApiError::field("action", error))?;
    let initial_protection = join
        .initial_protection
        .filter(|_| join.form.registering && crate::local_host::is_local_url(&join.form.url));
    super::super::friends::account_login(
        core,
        url,
        join.form.registering,
        join.form.invite.trim().to_owned(),
        expected,
        join.form.setup.invitation.as_ref().and_then(|i| i.authority.clone()),
        initial_protection,
    )
    .map_err(|error| ApiError::field("action", error))?;
    join.error = None;
    join.via_account = true;
    join.step = Step::Signing;
    Ok(())
}

/// Answers from Relay's core. Returns (changed, close).
pub(super) fn on_update(core: &mut Core, join: &mut Join, update: &Update) -> (bool, bool) {
    match update {
        Update::ServerChecked { resolved, url, request_id, result } if matches!(join.step, Step::Checking) => {
            let invited = !join.own_server && join.form.setup.invitation.is_some();
            let result = result.clone().map_err(|error| check_error(&join.form.url, invited, error));
            join.form.accept_checked(url, *request_id, result.clone(), resolved.clone());
            // A server this PC just created has a new identity; an older
            // community saved at the same local address must not be expected.
            if join.own_server && !join.account_ok && join.form.setup.verified_for(&join.form.url) {
                if let Ok(summary) = &result {
                    join.form.setup.saved_server_id = Some(summary.server_id.clone());
                }
            }
            if join.form.setup.verified_for(&join.form.url) {
                join.fallback_http = None;
                if join.form.setup.route_note.is_none()
                    && join.form.setup.invitation.is_none()
                    && !join.own_server
                {
                    join.form.setup.route_note = route_note(&join.form.url, join.tried_https);
                }
                join.step = Step::Account;
            } else if let Some(Err(error)) = &join.form.setup.result {
                let version_or_pin = error.contains("Relay ")
                    || error.contains("older version")
                    || error.contains("newer version")
                    || error.contains("different community");
                if !version_or_pin {
                    if let Some(http_url) = join.fallback_http.take() {
                        join.form.setup.edited(&mut join.form.invite);
                        join.form.url = http_url;
                        join.tried_https = true;
                        check(core, join, true);
                    }
                }
            }
            (true, false)
        }
        Update::RequestFailed { request_id, error }
            if matches!(join.step, Step::Signing) && join.auth_request == Some(*request_id) =>
        {
            join.auth_request = None;
            refused_attempt(join, error);
            (true, false)
        }
        // Only while no request of its own is out (a Relay account sign-in):
        // otherwise its failure is a RequestFailed, and this error is about
        // something else, like another server that is away.
        Update::Error(error) if matches!(join.step, Step::Signing) && join.auth_request.is_none() => {
            // As `authenticator_ui::required`.
            join.factor_required |= error == relay_protocol::AUTHENTICATOR_REQUIRED || error == relay_protocol::AUTHENTICATOR_INVALID;
            join.error = Some(friendly(error, join.form.registering));
            join.step = Step::Account;
            (true, false)
        }
        Update::Connected { url, bootstrap, .. } | Update::AccountLoginComplete { url, bootstrap, .. }
            if matches!(join.step, Step::Signing) && normalize_url(&join.form.url).ok().as_deref() == Some(url.as_str()) =>
        {
            joined(core, join, url, bootstrap);
            (true, true)
        }
        _ => (false, false),
    }
}

/// The server refused a sign-in, sign-up or guest name: back to the form with
/// the reason. What was typed stays, because the page still shows it and only
/// sends a field again when it changes; it goes when the join succeeds or the
/// dialog closes.
fn refused_attempt(join: &mut Join, error: &str) {
    let was_guest = only_a_name(join);
    if crate::guest_join::refusal_wants_account(error) {
        // The owner switched guests off since the check: the account
        // form, with the error above it.
        join.use_account = true;
        join.form.registering = true;
    }
    join.factor_required |= error == relay_protocol::AUTHENTICATOR_REQUIRED || error == relay_protocol::AUTHENTICATOR_INVALID;
    join.error = Some(if was_guest && error.trim() == "Access denied" {
        INVITATION_REFUSED.into()
    } else if join.form.registering && !join.form.invite.trim().is_empty() && error.trim() == "Access denied" {
        format!("{INVITATION_REFUSED} If you already have an account here, sign in.")
    } else {
        friendly(error, join.form.registering)
    });
    join.step = Step::Account;
}

/// What egui does after a successful join: remember the community, make it
/// the one Relay opens next time, and send the invitation's device proof once.
fn joined(core: &mut Core, join: &mut Join, url: &str, bootstrap: &relay_protocol::Bootstrap) {
    let mut saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    // Remember the server's canonical username regardless of input casing.
    let guest = bootstrap.user.role == relay_protocol::GUEST_ROLE;
    let username = bootstrap.user.username.clone();
    if let Some(entry) = saved.iter_mut().find(|s| s.url == url) {
        entry.guest = guest;
        entry.username = username;
        entry.name = bootstrap.server_name.clone();
        entry.server_id = bootstrap.server_id.clone();
        entry.iroh = crate::iroh_route::saved_for(url).or(entry.iroh.take());
    } else {
        saved.push(SavedCommunity {
            url: url.to_owned(),
            server_id: bootstrap.server_id.clone(),
            name: bootstrap.server_name.clone(),
            username,
            iroh: crate::iroh_route::saved_for(url),
            guest,
            ..Default::default()
        });
        if saved.len() > 12 {
            saved.remove(0);
        }
    }
    if let Err(error) = media::prefs_set("communities", &saved).and_then(|_| media::prefs_set("server", &url)) {
        log_line!("bridge", "could not remember the joined community: {error}");
    }
    let proof = join.form.setup.invitation.as_ref().and_then(|i| i.proof.clone());
    if let Some(proof) = proof {
        let origin = CommandOrigin { url: url.to_owned(), server_id: bootstrap.server_id.clone(), user_id: bootstrap.user.id.clone() };
        if let Err(refused) = core.send(Command::AttestInvitation { origin, proof }) {
            log_line!("bridge", "the invitation proof was not sent: {:?}", refused.body);
        }
    }
    join.landing = Some(landing(
        core,
        &bootstrap.server_id,
        join.form.setup.invitation.as_ref().and_then(|i| i.channel.as_deref()),
        &bootstrap.user.username,
        url,
    ));
    join.form.password.clear();
    join.form.reset_code.clear();
    join.form.new_password.clear();
}

/// `done.open` for the page: the community's guild id, and the channel's when
/// the invitation named one, plus `login` (`username@url`) so the start page
/// can enter the session the core already opened without asking for a password.
fn landing(core: &mut Core, server_id: &str, channel: Option<&str>, username: &str, url: &str) -> Value {
    use relay_fluxer_bridge::ids::Kind;
    let now = core.now_ms();
    let guild = core.ids().snowflake(Kind::Community, server_id, now);
    let channel = channel.map(|channel| core.ids().snowflake(Kind::Channel, &format!("{server_id}/{channel}"), now));
    let mut open = serde_json::json!({ "guild_id": guild.to_string() });
    if let Some(channel) = channel {
        open["channel_id"] = Value::String(channel.to_string());
    }
    serde_json::json!({ "open": open, "login": format!("{username}@{url}") })
}

/// The route check's "not the same server" speaks of a saved login. On an
/// invitation it means the address answered with another server's key. A link
/// naming the inviter's own 127.0.0.1 reaches this PC's own Relay (or
/// nothing), so say that instead.
fn check_error(url: &str, invited: bool, error: String) -> String {
    let refused = error == crate::host_route::NOT_THE_SAME_SERVER;
    if invited && crate::local_host::is_local_url(url) && (refused || error == crate::host_route::UNAVAILABLE) {
        return "This invitation points to the inviter's own PC (127.0.0.1), so it only works there. Ask your friend to update Relay and send a new invitation.".into();
    }
    if refused {
        return "The server at this invitation's address is not the server that made the invitation, so Relay stopped. Ask your friend for a new invitation.".into();
    }
    error
}

fn friendly(error: &str, registering: bool) -> String {
    let trimmed = error.trim();
    match trimmed {
        relay_protocol::AUTHENTICATOR_REQUIRED => "Enter the code from your authenticator app.".into(),
        relay_protocol::AUTHENTICATOR_INVALID => "That authenticator code didn't work. Try the newest code.".into(),
        "Access denied" if registering => {
            "This server only lets people with an invitation create an account. If you already have an account, sign in.".into()
        }
        "Access denied" => {
            "Access denied. Check your username and password, or ask the server owner for help.".into()
        }
        other if other.eq_ignore_ascii_case("Incorrect username or password") => {
            "Wrong username or password. Check for typos and try again, or choose Forgot your password?.".into()
        }
        other if other.contains("Cannot reach") || other == crate::network::SERVER_TIMEOUT => {
            "Could not reach this server. Check the address, port and firewall, and make sure the server is running.".into()
        }
        other => other.to_owned(),
    }
}

/// The routing job, polled on every pass of the bridge loop.
pub(super) fn tick(core: &mut Core, join: &mut Join) -> bool {
    if join.via_account && matches!(join.step, Step::Signing) {
        use super::super::friends::Status;
        return match super::super::friends::account_login_status() {
            Status::Connecting | Status::Connected => false,
            Status::Failed(error) => {
                join.via_account = false;
                join.error = Some(error);
                join.step = Step::Account;
                true
            }
            Status::NotConnected => {
                join.via_account = false;
                join.step = Step::Account;
                true
            }
        };
    }
    if let Step::Private(state) = &mut join.step {
        let mut changed = false;
        let mut ready = false;
        if let Some(rx) = &state.pending {
            match rx.try_recv() {
                Ok(result) => {
                    ready = result.as_ref().is_ok_and(|s| s.phase == "ready");
                    state.result = Some(result);
                    state.pending = None;
                    state.last_poll = Some(Instant::now());
                    changed = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    state.pending = None;
                    state.result = Some(Err("The private connection check stopped.".into()));
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &state.system_pending {
            match rx.try_recv() {
                Ok(result) => {
                    state.system_result = Some(result);
                    state.system_pending = None;
                    changed = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    state.system_pending = None;
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if ready {
            check(core, join, false);
            return true;
        }
        let should_poll = state.pending.is_none()
            && state.last_poll.is_none_or(|at| at.elapsed() >= Duration::from_secs(2))
            && state.result.as_ref().is_some_and(|r| {
                r.as_ref()
                    .is_ok_and(|s| matches!(s.phase.as_str(), "connecting" | "needs_login"))
            });
        if should_poll {
            state.start_embedded(core.repaint_context(), false);
        }
        return changed;
    }
    let Step::Routing(job) = &mut join.step else {
        return false;
    };
    match job.poll() {
        Some(outcome) => {
            let original = job.original.clone();
            finish(core, join, original, outcome);
            true
        }
        // The waiting text changes after 2 s and 10 s.
        None => {
            let waited = job.waited();
            [Duration::from_secs(2), Duration::from_secs(10)]
                .iter()
                .any(|mark| waited >= *mark && waited < *mark + Duration::from_millis(150))
        }
    }
}

fn text_field(id: &str, label: &str, value: &str, placeholder: Option<&str>, max: u32) -> Field {
    Field::Text {
        id: id.into(),
        label: label.into(),
        value: value.into(),
        placeholder: placeholder.map(Into::into),
        max: Some(max),
        error: None,
    }
}

fn use_tailscale() -> Action {
    Action::new("use_tailscale", "Use Tailscale instead", Variant::Secondary)
}

pub(super) fn view(join: &Join) -> FlowView {
    let title = match (join.own_server, join.account_ok, join.direct_sign_in) {
        (true, true, _) => "Open a server on this PC",
        (true, false, _) => "Host a server on this PC",
        (false, _, true) => "Sign in to a server",
        (false, _, false) => "Join with an invitation",
    };
    let mut view = FlowView { title: title.into(), ..Default::default() };
    let own = join.own_server;
    let direct = join.direct_sign_in;
    // On this PC's own server there is no invitation to swap; its dialog
    // offers Cancel instead.
    let another = || {
        if own {
            Action::new("cancel_own", "Cancel", Variant::Secondary)
        } else if direct {
            Action::new("another", "Use another address", Variant::Secondary)
        } else {
            Action::new("another", "Use another invitation", Variant::Secondary)
        }
    };
    match &join.step {
        Step::Paste => {
            if direct {
                view.blocks.push(Block::Text {
                    text: "Enter the address of the server where you already have an account, or paste an invitation link.".into(),
                });
                view.fields.push(text_field("invitation", "Server address", &join.text, Some("myserver.example or 1.2.3.4:4580"), 8192));
                view.blocks.push(Block::Note {
                    text: "Relay tries HTTPS first, then HTTP if needed, and checks the server before you sign in.".into(),
                });
                let mut button = Action::new("join", "Continue", Variant::Primary);
                button.enabled = !join.text.trim().is_empty();
                view.actions.push(button);
            } else {
                view.blocks.push(Block::Text {
                    text: "Paste the invitation your friend sent you, or the address of a server where you already have an account.".into(),
                });
                view.fields.push(text_field("invitation", "Invitation or server address", &join.text, Some("https://… or relay://…"), 8192));
                view.blocks.push(Block::Note { text: "Relay checks the connection before you sign in.".into() });
                let mut join_button = Action::new("join", "Join server", Variant::Primary);
                join_button.enabled = !join.text.trim().is_empty();
                view.actions.push(join_button);
            }
        }
        Step::Routing(job) => {
            let waited = job.waited();
            let detail = if waited > Duration::from_secs(10) {
                "This is taking longer than usual. Your friend's PC may be off or Relay closed there. You can cancel and try again later."
            } else if waited > Duration::from_secs(2) {
                "Trying each way your friend offered and picking the fastest."
            } else {
                "This usually takes a few seconds."
            };
            view.blocks.push(Block::Status { text: "Connecting to your friend's server…".into(), busy: true });
            view.blocks.push(Block::Note { text: detail.into() });
            view.actions.push(Action::new("cancel", "Cancel", Variant::Secondary));
        }
        Step::Refused(refused) => {
            if refused.overridable {
                view.blocks.push(Block::Warning { title: "This connection isn't secure".into(), text: refused.message.clone() });
                view.blocks.push(Block::Note {
                    text: "Only continue if you trust the network you are on, for example your own home.".into(),
                });
                view.actions.push(another());
                view.actions.push(Action::new("allow_once", "Use it anyway", Variant::Danger));
            } else {
                view.blocks.push(Block::Warning { title: "Relay could not connect".into(), text: refused.message.clone() });
                view.actions.push(another());
                if tailscale_left(join).is_some() {
                    view.actions.push(use_tailscale());
                }
                view.actions.push(Action::new("retry", "Try again", Variant::Primary));
            }
        }
        Step::Private(state) => {
            view.blocks.push(Block::Text {
                text: "This invitation uses Tailscale. Connect with your Tailscale account so Relay can reach the server.".into(),
            });
            view.blocks.push(Block::Note {
                text: "Don't want a Tailscale account? Ask your friend to open Server settings, Hosting in Relay, choose to let friends join without Tailscale, and send you a new invitation.".into(),
            });
            let share = join
                .form
                .setup
                .invitation
                .as_ref()
                .and_then(|i| i.network_share.as_deref())
                .filter(|url| crate::invitation::valid_share_url(url));
            if share.is_some() {
                view.blocks.push(Block::Note {
                    text: "If you haven't accepted your friend's Tailscale share yet, accept it in your browser first.".into(),
                });
                view.actions.push(Action::new(
                    "tailscale_access",
                    "Accept Tailscale access",
                    Variant::Secondary,
                ));
            }
            let waiting = state.pending.is_some()
                || state.result.as_ref().is_some_and(|r| {
                    r.as_ref()
                        .is_ok_and(|s| matches!(s.phase.as_str(), "connecting" | "needs_login"))
                });
            match &state.result {
                Some(Err(error)) => {
                    view.blocks.push(Block::Error { text: error.clone() });
                }
                Some(Ok(status)) if status.phase == "needs_login" => {
                    view.blocks.push(Block::Status {
                        text: "Sign in with Tailscale in your browser, then come back here. Relay continues automatically.".into(),
                        busy: true,
                    });
                    if state.auth_url().is_some() {
                        view.actions.push(Action::new(
                            "tailscale_sign_in",
                            "Sign in with Tailscale",
                            Variant::Primary,
                        ));
                    }
                }
                Some(Ok(status)) if status.phase == "ready" => {
                    view.blocks.push(Block::Success {
                        text: "Signed in to Tailscale.".into(),
                    });
                }
                Some(Ok(status)) if matches!(status.phase.as_str(), "error" | "stopped") => {
                    view.blocks.push(Block::Error {
                        text: status.message.clone(),
                    });
                }
                _ => {
                    view.blocks.push(Block::Status {
                        text: "Preparing your private connection…".into(),
                        busy: true,
                    });
                }
            }
            if !waiting {
                view.actions.push(Action::new(
                    "retry_private",
                    "Try connection again",
                    Variant::Primary,
                ));
            }
            if state.system_pending.is_some() {
                view.blocks.push(Block::Status {
                    text: "Checking installed Tailscale…".into(),
                    busy: true,
                });
            } else if let Some(result) = &state.system_result {
                match result {
                    Ok(status) if status.address.is_some() => {
                        view.blocks.push(Block::Success {
                            text: status.message.clone(),
                        });
                        view.actions.push(Action::new(
                            "use_system_tailscale",
                            "Continue with Tailscale",
                            Variant::Primary,
                        ));
                    }
                    Ok(status) => {
                        view.blocks.push(Block::Note {
                            text: status.message.clone(),
                        });
                    }
                    Err(error) => {
                        view.blocks.push(Block::Error { text: error.clone() });
                    }
                }
            } else {
                view.actions.push(Action::new(
                    "check_system_tailscale",
                    "Use installed Tailscale",
                    Variant::Secondary,
                ));
            }
            view.actions.push(another());
        }
        Step::Checking => match &join.form.setup.result {
            Some(Err(error)) => {
                let unreachable = error.contains("Cannot reach") || error == crate::network::SERVER_TIMEOUT;
                if unreachable && own {
                    view.blocks.push(Block::Warning {
                        title: "Your server didn't respond".into(),
                        text: "It may still be starting. Try again in a moment.".into(),
                    });
                } else if unreachable && join.form.setup.invitation.is_none() {
                    view.blocks.push(Block::Warning {
                        title: "Could not reach this server".into(),
                        text: "Check the address and port, make sure the server is running, and check your firewall or VPN. If the server uses Tailscale, make sure Tailscale is connected.".into(),
                    });
                } else if unreachable {
                    view.blocks.push(Block::Warning {
                        title: "Your friend's server didn't respond".into(),
                        text: "Ask your friend to open Relay (under their server's name it should say \"Friends can join\"), or check the address, port and firewall.".into(),
                    });
                } else {
                    view.blocks.push(Block::Warning { title: "Relay could not connect".into(), text: error.clone() });
                }
                view.actions.push(another());
                if tailscale_left(join).is_some() {
                    view.actions.push(use_tailscale());
                }
                view.actions.push(Action::new("retry", "Try again", Variant::Primary));
            }
            _ => {
                let text = if own {
                    "Connecting to your server on this PC…"
                } else if direct {
                    "Connecting to the server…"
                } else {
                    "Connecting to your friend's server…"
                };
                view.blocks.push(Block::Status { text: text.into(), busy: true });
                view.actions.push(another());
            }
        },
        Step::Account | Step::Signing => account_view(join, &mut view),
        Step::Cleartext => {
            let (title, body) = crate::cleartext::dialog_text(&join.form.url);
            view.blocks.push(Block::Warning { title, text: body });
            view.blocks.push(Block::Note { text: "Safer: ask the host for an https:// or iroh invitation.".into() });
            view.actions.push(Action::new("cancel_plain", "Cancel", Variant::Secondary));
            view.actions.push(Action::new("allow_plain", "Sign in anyway", Variant::Danger));
        }
    }
    if let Some(error) = &join.error {
        view.blocks.push(Block::Error { text: error.clone() });
    }
    view
}

fn account_view(join: &Join, view: &mut FlowView) {
    account_view_for(join, view, super::super::account::relay_account().is_some());
}

fn account_view_for(join: &Join, view: &mut FlowView, signed_in: bool) {
    let server_name = match &join.form.setup.result {
        Some(Ok(server)) => Some(server.server_name.clone()),
        _ => None,
    };
    let registering = join.form.registering;
    view.title = match (&server_name, registering) {
        (Some(name), true) => format!("Join {name}"),
        (Some(name), false) => format!("Sign in to {name}"),
        (None, true) => "Create your account".into(),
        (None, false) => "Sign in".into(),
    };
    if join.own_server {
        view.title = if join.account_ok { "Open a server on this PC" } else { "Host a server on this PC" }.into();
    }
    if let Some(note) = &join.form.setup.route_note {
        // Plain HTTP is a warning, not a success: nothing on the way is encrypted.
        view.blocks.push(if note.contains("not encrypted") {
            Block::Warning { title: "Not encrypted".into(), text: note.clone() }
        } else {
            Block::Success { text: note.clone() }
        });
    }
    let signing = matches!(join.step, Step::Signing);
    if join.via_account && signing {
        view.blocks.push(Block::Status { text: "Confirm in your browser that it's you…".into(), busy: true });
        view.blocks.push(Block::Note { text: "Relay opened your Relay account's page. Come back here when it says you're done.".into() });
        view.actions.push(Action::new("cancel_account", "Cancel", Variant::Secondary));
        return;
    }
    // A verified invitation can use the current profile. Keep older local
    // credentials accessible without asking everyone for another password.
    if signed_in && !join.server_credentials && !join.resetting && !signing
        && !join.own_server && !join.form.invite.trim().is_empty()
        && crate::community::account_destination(&join.form.url).is_ok()
    {
        view.actions.push(Action::new("server_credentials", "Use a server account", Variant::Secondary));
        view.actions.push(Action::new("relay_account", "Continue with my Relay account", Variant::Primary));
        return;
    }
    view.blocks.push(Block::Text {
        text: if registering && join.own_server {
            "This is a new, empty server on this PC. Create the first account — it owns and manages this server."
        } else if registering && !guests_welcome(join) {
            "This server doesn't take guests, so you need an account here. Choose a username and password for it."
        } else if registering {
            "Choose a username and password for this server."
        } else {
            "Use the username and password you made on this server."
        }
        .into(),
    });
    if join.resetting {
        reset_view(join, view);
        return;
    }
    if only_a_name(join) {
        guest_view(join, server_name, view);
        return;
    }
    view.fields.push(text_field("username", "Username", &join.form.username, None, 32));
    view.fields.push(Field::password(
        "password",
        "Password",
        if registering { "Use at least 10 characters." } else { "" },
    ));
    if !registering && join.factor_required {
        view.fields.push(text_field("second_factor", "Authenticator code", "", Some("123456"), 16));
    }
    view.fields.push(Field::Check {
        id: "remember".into(),
        label: "Keep me signed in".into(),
        description: None,
        value: join.remember,
    });
    if signed_in {
        let mut account = Action::new("relay_account", "Continue with my Relay account", Variant::Secondary);
        account.enabled = !signing;
        view.actions.push(account);
    }
    let mut switch = Action::new(
        "switch_mode",
        if registering { "I already have an account here" } else { "Create an account" },
        Variant::Secondary,
    );
    switch.enabled = !signing;
    // Nobody has an account on a server that waits for its first one.
    let first = join.own_server && registering
        && matches!(&join.form.setup.result, Some(Ok(server)) if server.setup_required == Some(true));
    if !first {
        view.actions.push(switch);
    }
    if guests_welcome(join) && join.use_account && !join.own_server && super::super::account::relay_account().is_none() {
        let mut guest = Action::new("only_a_name", "Join with only a name", Variant::Secondary);
        guest.enabled = !signing;
        view.actions.push(guest);
    }
    let mut submit = Action::new(
        "submit",
        if signing {
            "Connecting…"
        } else if registering && join.own_server {
            "Create the first account"
        } else if registering {
            "Create account and join"
        } else {
            "Sign in"
        },
        Variant::Primary,
    );
    submit.enabled = !signing;
    submit.busy = signing;
    view.actions.push(submit);
    if !registering {
        let mut forgot = Action::new("forgot", "Forgot your password?", Variant::Secondary);
        forgot.enabled = !signing;
        view.actions.insert(0, forgot);
        if crate::passkeys::available() {
            let mut passkey = Action::new("passkey", "Sign in with a passkey", Variant::Secondary);
            passkey.enabled = !signing;
            view.actions.insert(1, passkey);
        }
    }
}

/// "Join with only a name" (egui `guest_name_form`).
fn guest_view(join: &Join, server_name: Option<String>, view: &mut FlowView) {
    view.title = server_name.map_or("Join this server".to_owned(), |name| format!("Join {name}"));
    // The account step's line is for passwords; a guest gets its own.
    view.blocks.retain(|block| !matches!(block, Block::Text { .. }));
    view.blocks.push(Block::Text { text: "Choose the name people here will see. No password needed.".into() });
    view.fields.push(text_field("guest_name", "Your name", &join.guest_name, None, 32));
    view.blocks.push(Block::Note { text: "You join as a guest. You can keep your place later with a password.".into() });
    let signing = matches!(join.step, Step::Signing);
    let mut account = Action::new("use_account", "Use an account instead", Variant::Secondary);
    account.enabled = !signing;
    view.actions.push(account);
    let mut submit = Action::new("guest_join", if signing { "Joining…" } else { "Join" }, Variant::Primary);
    // The page does not ask again while typing, so an empty name is
    // answered on "Join" (`valid_name`), like a missing password.
    submit.enabled = !signing;
    submit.busy = signing;
    view.actions.push(submit);
}

/// "Use a reset or recovery code", as the egui section under sign-in.
fn reset_view(join: &Join, view: &mut FlowView) {
    view.title = "Set a new password".into();
    view.blocks.push(Block::Text {
        text: "For a community password: after the community moved to a new host, or if you forgot it. Ask an administrator for a reset code, or use the recovery code you saved.".into(),
    });
    view.fields.push(text_field("username", "Username", &join.form.username, None, 32));
    view.fields.push(Field::password("reset_code", "Reset or recovery code", "1a2b-3c4d-…"));
    view.fields.push(Field::password("new_password", "New password", "At least 10 characters"));
    view.fields.push(Field::Check {
        id: "remember".into(),
        label: "Keep me signed in".into(),
        description: None,
        value: join.remember,
    });
    let signing = matches!(join.step, Step::Signing);
    let mut back = Action::new("back_to_sign_in", "Back to sign in", Variant::Secondary);
    back.enabled = !signing;
    view.actions.push(back);
    let mut submit = Action::new("submit", if signing { "Connecting…" } else { "Set new password and sign in" }, Variant::Primary);
    submit.enabled = !signing;
    submit.busy = signing;
    view.actions.push(submit);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "759d7267-21d3-43f0-a557-f294f6a2bb6b";

    fn join(step: Step) -> Join {
        let mut j = start(&serde_json::json!({}));
        j.step = step;
        j
    }

    #[test]
    fn paste_step_needs_text_before_join() {
        let mut j = join(Step::Paste);
        let empty = view(&j);
        assert!(empty.actions.iter().any(|a| a.id == "join" && !a.enabled));
        input(&mut j, "invitation", &Value::String("x".into())).unwrap();
        assert!(view(&j).actions.iter().any(|a| a.id == "join" && a.enabled));
        assert!(input(&mut j, "password", &Value::String("x".into())).is_err(), "no password on the paste step");
    }

    #[test]
    fn account_step_switches_between_register_and_sign_in() {
        let mut j = join(Step::Account);
        j.form.registering = true;
        let v = view(&j);
        assert_eq!(v.title, "Create your account");
        assert!(v.actions.iter().any(|a| a.id == "submit" && a.label == "Create account and join"));
        j.form.registering = false;
        j.factor_required = true;
        let v = view(&j);
        assert!(v.fields.iter().any(|f| f.id() == "second_factor"));
        assert!(v.actions.iter().any(|a| a.label == "Sign in"));
    }

    #[test]
    fn a_refused_attempt_keeps_the_password_the_page_still_shows() {
        // "Create account", the name is taken, "I already have an account
        // here", "Sign in": the page sends a field only when it changes.
        let mut j = join(Step::Account);
        j.form.registering = true;
        input(&mut j, "username", &Value::String("mira".into())).unwrap();
        input(&mut j, "password", &Value::String("copper meadow lantern".into())).unwrap();
        j.step = Step::Signing;
        assert!(view(&j).fields.iter().any(|f| f.id() == "password"), "the field stays on the page");
        refused_attempt(&mut j, "Access denied");
        assert!(matches!(j.step, Step::Account) && j.error.is_some());
        assert_eq!((j.form.username.as_str(), j.form.password.as_str()), ("mira", "copper meadow lantern"));
    }

    #[test]
    fn private_and_refused_steps_offer_a_way_back() {
        let invitation = Invitation::new("http://203.0.113.9:4580", ID, "CODE").unwrap();
        for step in [
            Step::Private(Box::new(PrivateState::default())),
            Step::Refused(Refused { invitation, message: "plain".into(), overridable: true, shared_account: false }),
        ] {
            let v = view(&join(step));
            assert!(v.actions.iter().any(|a| a.id == "another"));
        }
    }

    #[test]
    fn private_step_offers_tailscale_sign_in_and_never_mentions_classic() {
        let mut state = Box::new(PrivateState::default());
        state.result = Some(Ok(crate::embedded_network::Status {
            phase: "needs_login".into(),
            message: String::new(),
            auth_url: Some("https://login.tailscale.com/a/example".into()),
            address: None,
        }));
        let j = join(Step::Private(state));
        let v = view(&j);
        assert!(v.actions.iter().any(|a| a.id == "tailscale_sign_in"));
        assert!(!serde_json::to_string(&v).unwrap().to_lowercase().contains("classic"));
    }

    #[test]
    fn plain_http_to_another_machine_asks_before_the_password_goes_out() {
        let mut j = join(Step::Cleartext);
        j.form.url = "http://203.0.113.9:4580".into();
        let v = view(&j);
        assert!(v.blocks.iter().any(|b| matches!(b, Block::Warning { title, .. } if title == "This connection is not encrypted")));
        assert!(v.actions.iter().any(|a| a.id == "allow_plain") && v.actions.iter().any(|a| a.id == "cancel_plain"));
    }

    #[test]
    fn a_server_over_iroh_is_not_called_unencrypted() {
        let iroh = format!("http://{}.iroh:4580", "ab".repeat(32));
        assert_eq!(route_note(&iroh, false).as_deref(), Some("Connected over iroh (encrypted)."));
        assert!(route_note("http://192.0.2.7:4580", false).unwrap().contains("not encrypted"));
    }

    #[test]
    fn reset_asks_for_the_code_and_a_new_password_and_never_echoes_them() {
        let mut j = join(Step::Account);
        j.form.registering = false;
        assert!(view(&j).actions.iter().any(|a| a.id == "forgot"));
        j.resetting = true;
        input(&mut j, "reset_code", &Value::String("1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d".into())).unwrap();
        input(&mut j, "new_password", &Value::String("copper meadow lantern".into())).unwrap();
        let v = view(&j);
        assert_eq!(v.title, "Set a new password");
        assert!(v.fields.iter().any(|f| f.id() == "reset_code") && v.fields.iter().any(|f| f.id() == "new_password"));
        let text = serde_json::to_string(&v).unwrap();
        assert!(!text.contains("1a2b3c4d") && !text.contains("copper meadow"));
    }

    fn welcoming(guests: bool) -> crate::connection_setup::ServerSummary {
        serde_json::from_value(serde_json::json!({
            "ok": true, "server_name": "Game night", "server_id": ID, "protocol_version": relay_protocol::API_PROTOCOL_VERSION,
            "rtc_enabled": true, "guest_join": guests,
        }))
        .unwrap()
    }

    #[test]
    fn invited_profile_can_join_without_a_second_password() {
        let mut j = join(Step::Account);
        j.form.registering = true;
        j.form.invite = "invite-code".into();
        j.form.setup.result = Some(Ok(welcoming(false)));
        for url in ["https://example.test".to_owned(), format!("http://{}.iroh:4580", "a".repeat(64))] {
            j.form.url = url;
            j.server_credentials = false;
            let mut v = FlowView::default();
            account_view_for(&j, &mut v, true);
            assert!(v.fields.is_empty());
            assert!(v.actions.iter().any(|a| a.id == "relay_account" && a.enabled));
            assert!(v.actions.iter().any(|a| a.id == "server_credentials"));
            j.server_credentials = true;
            let mut legacy = FlowView::default();
            account_view_for(&j, &mut legacy, true);
            assert!(legacy.fields.iter().any(|f| f.id() == "password"));
        }
    }

    #[test]
    fn a_server_that_welcomes_guests_asks_only_for_a_name() {
        let mut j = join(Step::Account);
        j.form.registering = true;
        j.form.invite = "invite-code".into();
        j.form.setup.result = Some(Ok(welcoming(true)));
        j.guest_name = String::new();
        let v = view(&j);
        assert_eq!(v.title, "Join Game night");
        assert!(v.fields.iter().any(|f| f.id() == "guest_name"));
        assert!(!v.fields.iter().any(|f| f.id() == "password"), "no password for a guest");
        assert!(v.actions.iter().any(|a| a.id == "guest_join" && a.enabled));
        input(&mut j, "guest_name", &Value::String("Bo".into())).unwrap();
        assert_eq!(j.guest_name, "Bo");

        // "Use an account instead", and back.
        j.use_account = true;
        let v = view(&j);
        assert!(v.fields.iter().any(|f| f.id() == "password"));
        assert!(v.actions.iter().any(|a| a.id == "only_a_name"));
        j.use_account = false;

        // The first account of a server made on this PC is never a guest.
        j.own_server = true;
        assert!(!view(&j).fields.iter().any(|f| f.id() == "guest_name"));
    }

    #[test]
    fn signing_in_by_address_opens_on_username_and_password() {
        // "Sign in to a server": no invitation, so no guest form, and the
        // first button is Sign in, even on a server that welcomes guests.
        let mut j = join(Step::Account);
        j.form.registering = false;
        j.form.setup.result = Some(Ok(welcoming(true)));
        let v = view(&j);
        assert_eq!(v.title, "Sign in to Game night");
        assert!(!v.fields.iter().any(|f| f.id() == "guest_name"));
        assert!(v.fields.iter().any(|f| f.id() == "password"));
        assert!(!v.actions.iter().any(|a| a.id == "only_a_name"));
        assert!(v.actions.iter().any(|a| a.id == "submit" && a.label == "Sign in"));
    }

    #[test]
    fn a_server_without_guests_shows_the_account_form_only() {
        let mut j = join(Step::Account);
        j.form.setup.result = Some(Ok(welcoming(false)));
        let v = view(&j);
        assert!(!v.fields.iter().any(|f| f.id() == "guest_name"));
        assert!(!v.actions.iter().any(|a| a.id == "only_a_name"));
    }

    #[test]
    fn the_password_is_never_sent_to_the_page() {
        let mut j = join(Step::Account);
        j.form.password = "secret-password".into();
        let text = serde_json::to_string(&view(&j)).unwrap();
        assert!(!text.contains("secret-password"));
    }

    #[test]
    fn bare_server_address_tries_https_then_http() {
        let (https, http) = parse_server_address("1.2.3.4:4580").unwrap();
        assert_eq!(https, "https://1.2.3.4:4580");
        assert_eq!(http.as_deref(), Some("http://1.2.3.4:4580"));

        let (explicit, fallback) = parse_server_address("http://127.0.0.1:4580").unwrap();
        assert_eq!(explicit, "http://127.0.0.1:4580");
        assert!(fallback.is_none());

        assert!(parse_server_address("has space").is_err());
        assert!(parse_server_address("hello").is_err());
        assert!(parse_server_address("localhost").is_ok());
    }

    #[test]
    fn an_invitation_to_the_inviters_own_pc_says_so() {
        let mine = crate::host_route::NOT_THE_SAME_SERVER.to_owned();
        let local = check_error(LOCAL_URL, true, mine.clone());
        assert!(local.contains("127.0.0.1") && !local.contains("saved login"));
        let away = check_error(LOCAL_URL, true, crate::host_route::UNAVAILABLE.into());
        assert!(away.contains("127.0.0.1"));
        // Hosting or typing this PC's own address keeps the plain answer.
        assert_eq!(check_error(LOCAL_URL, false, crate::host_route::UNAVAILABLE.into()), crate::host_route::UNAVAILABLE);
        let other = check_error("https://relay.example.org", true, mine);
        assert!(other.contains("new invitation") && !other.contains("saved login"));
        assert_eq!(check_error(LOCAL_URL, true, "Busy".into()), "Busy");
    }

    #[test]
    fn friendly_errors_explain_sign_up_refused_and_wrong_password() {
        let refused = friendly("Access denied", true);
        assert!(refused.contains("invitation") && refused.contains("sign in"));
        let wrong = friendly("Incorrect username or password", false);
        assert!(wrong.contains("Wrong username or password"));
    }

    #[test]
    fn new_local_server_explicitly_says_new_empty_server() {
        let mut j = join(Step::Account);
        j.own_server = true;
        j.form.registering = true;
        let v = view(&j);
        let text = serde_json::to_string(&v).unwrap();
        assert!(text.contains("new, empty server"));
        assert!(v.actions.iter().any(|a| a.id == "submit" && a.label == "Create the first account"));
    }
}
