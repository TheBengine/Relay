//! "Move this community" (`flow.open {kind: "handover"}`, row R44), opened
//! from the Hosts tab. The relay-web form of the egui section in
//! `handover_ui.rs`: the same steps, words, consents and
//! `handover_client::Action`s, sent as `Command::Handover`, with progress
//! from `Update::Handover`.
//!
//! The move state is kept per signed-in account, outside the dialog, as in
//! egui: closing the dialog never stops a transfer ("Stop on this PC" does),
//! and opening it again shows where the move is.

use super::super::super::Core;
use crate::handover_client::{Action as Move, Fault, Stage, View};
use crate::network::{Command, CommandOrigin, Update};
use crate::relay_web::panel::{Action, Block, Field, FlowView, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode};
use relay_protocol::handover::Phase;
use relay_protocol::{Bootstrap, PERMISSION_ADMIN};
use serde_json::Value;
use std::cell::RefCell;

/// egui `handover_ui::State`.
#[derive(Default)]
struct State {
    owner: Option<CommandOrigin>,
    request: Option<u64>,
    view: Option<View>,
    error: Option<String>,
    target_url: String,
    invitation: String,
    consent: bool,
    pause_consent: bool,
    stop_consent: bool,
    last_check: Option<std::time::Instant>,
}

impl State {
    /// egui `State::receive`: only this account's latest request, in order.
    fn receive(&mut self, mut view: View) -> bool {
        if self.owner.as_ref() != Some(&view.origin) || self.request != Some(view.request_id) {
            return false;
        }
        if let Some(old) = &self.view {
            if old.request_id == view.request_id && old.sequence >= view.sequence {
                return false;
            }
            if view.status.is_none() {
                view.status = old.status.clone();
            }
            if view.card.is_none() {
                view.card = old.card.clone();
            }
        }
        let preparation = |v: Option<&View>| {
            v.and_then(|v| v.status.as_ref()).and_then(|s| s.preparation.as_ref()).map(|p| p.id.clone())
        };
        if preparation(self.view.as_ref()) != preparation(Some(&view)) {
            self.consent = false;
            self.pause_consent = false;
            self.stop_consent = false;
        }
        self.error = view.fault.map(|f| f.message().to_owned());
        if view.finished {
            self.request = None;
        }
        self.view = Some(view);
        true
    }
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// What the dialog needs from the community's snapshot, refreshed on every
/// action and update (the view itself is drawn without the core).
pub(super) struct Handover {
    community: String,
    origin: CommandOrigin,
    admin: bool,
    user_id: String,
    members: Vec<(String, String)>,
    host_authority: Option<relay_protocol::handover::RoutePin>,
    private_setup: bool,
    finish_enabled: bool,
}

fn snapshot(core: &Core, community: &str) -> Option<Handover> {
    let (bootstrap, url) = super::super::selected(core, Some(community))?;
    Some(from_bootstrap(bootstrap, url))
}

fn from_bootstrap(bootstrap: &Bootstrap, url: &str) -> Handover {
    Handover {
        community: bootstrap.server_id.clone(),
        origin: super::super::origin_of(bootstrap, url),
        admin: bootstrap.has_permission(PERMISSION_ADMIN),
        user_id: bootstrap.user.id.clone(),
        members: bootstrap.members.iter().map(|m| (m.id.clone(), m.username.clone())).collect(),
        host_authority: bootstrap.host_authority.clone(),
        private_setup: bootstrap.capabilities.iter().any(|c| c == "handover-private-setup-v1"),
        finish_enabled: super::super::hosts::planned_handover(bootstrap),
    }
}

/// egui `handover_tick`: another account's move state is stopped and dropped.
fn own(core: &Core, origin: &CommandOrigin) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.owner.as_ref() != Some(origin) {
            if let Some(old) = state.owner.take() {
                let _ = core.send(Command::StopHandover { origin: old, account_change: true });
            }
            *state = State { owner: Some(origin.clone()), ..State::default() };
        }
    });
}

pub(super) fn start(core: &mut Core, params: &Value) -> Result<Handover, ApiError> {
    let community = super::super::community_of(core, params);
    let (bootstrap, url) = super::super::selected(core, community.as_deref())
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    if !bootstrap.capabilities.iter().any(|c| c == "handover-preparation-v1") {
        return Err(ApiError::not_available("This community's server cannot move to another PC."));
    }
    let flow = from_bootstrap(bootstrap, url);
    own(core, &flow.origin);
    // The status is checked once when the dialog first opens.
    let fresh = STATE.with(|state| {
        let state = state.borrow();
        state.request.is_none() && state.view.is_none()
    });
    if fresh {
        request(core, &flow, Move::Inspect);
    }
    Ok(flow)
}

/// egui `handover_request`.
fn request(core: &mut Core, flow: &Handover, action: Move) {
    if STATE.with(|state| state.borrow().request.is_some()) {
        return;
    }
    if !matches!(action, Move::Inspect | Move::Decline | Move::Cancel) {
        let _ = core.send(Command::KeepSignedInForMove { origin: flow.origin.clone() });
    }
    let request_id = core.request_id();
    let sent = core.send(Command::Handover { origin: flow.origin.clone(), action, request_id });
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        match sent {
            Ok(()) => {
                state.owner = Some(flow.origin.clone());
                state.request = Some(request_id);
                state.last_check = Some(std::time::Instant::now());
                state.error = None;
            }
            Err(refused) => {
                state.error = Some(
                    refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.").to_owned(),
                )
            }
        }
    });
}

pub(super) fn input(field: &str, value: &Value) -> Result<(), ApiError> {
    let text = || value.as_str().map(str::to_owned).ok_or_else(|| ApiError::field(field, "Expected text."));
    let flag = || value.as_bool().ok_or_else(|| ApiError::field(field, "Expected on or off."));
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        match field {
            "target_url" => state.target_url = text()?.chars().take(2048).collect(),
            "invitation" => state.invitation = text()?.chars().take(8192).collect(),
            "consent" => state.consent = flag()?,
            "pause_consent" => state.pause_consent = flag()?,
            "stop_consent" => state.stop_consent = flag()?,
            _ => return Err(ApiError::field("field", "This step has no such field.")),
        }
        Ok(())
    })
}

/// Follow the other PC during a pending offer. Never advance a transfer,
/// invalidate a completed media check, or send a consent automatically.
pub(super) fn tick(core: &mut Core, flow: &mut Handover) -> bool {
    let due = STATE.with(|slot| {
        let state = slot.borrow();
        state.owner.as_ref() == Some(&flow.origin) && state.request.is_none()
            && state.error.is_none()
            && state.last_check.is_some_and(|at| at.elapsed() >= std::time::Duration::from_secs(5))
            && state.view.as_ref().and_then(|v| v.status.as_ref())
                .and_then(|s| s.preparation.as_ref())
                .is_some_and(|p| p.phase == Phase::Offered && p.target_user_id != flow.origin.user_id)
    });
    if !due { return false; }
    let Some(fresh) = snapshot(core, &flow.community) else { return false };
    if fresh.origin != flow.origin { return false; }
    *flow = fresh;
    request(core, flow, Move::Inspect);
    true
}

fn final_action_allowed(id: &str, phase: Phase, received: bool, retired: bool,
    checked: bool, pause_consent: bool, stop_consent: bool) -> bool {
    match id {
        "freeze" => phase == Phase::Accepted && !retired && pause_consent,
        "complete" => phase == Phase::Frozen && received && !retired && checked && stop_consent,
        "retry_grant" => phase == Phase::Frozen && retired,
        _ => false,
    }
}

fn may_finalize(flow: &Handover, state: &State, id: &str) -> bool {
    if !flow.finish_enabled || !flow.admin || state.request.is_some()
        || state.owner.as_ref() != Some(&flow.origin) { return false; }
    let Some(view) = state.view.as_ref() else { return false };
    let Some(status) = &view.status else { return false };
    let Some(preparation) = &status.preparation else { return false };
    if status.server_id != flow.origin.server_id || view.origin != flow.origin || !view.finished {
        return false;
    }
    final_action_allowed(id, preparation.phase, status.received.is_some(), status.retired.is_some(),
        view.stage == Stage::Checked && view.fault.is_none(), state.pause_consent, state.stop_consent)
}

/// A button. Returns true when the dialog should close.
pub(super) fn action(core: &mut Core, flow: &mut Handover, id: &str) -> Result<bool, ApiError> {
    if let Some(fresh) = snapshot(core, &flow.community) {
        *flow = fresh;
    } else {
        return Err(ApiError::new(ErrorCode::NotSignedIn, "Connect to this community again first."));
    }
    own(core, &flow.origin);
    let (consent, final_allowed, target, card) = STATE.with(|state| {
        let s = state.borrow();
        (s.consent, may_finalize(flow, &s, id), s.target_url.trim().to_owned(), s.invitation.clone())
    });
    let chosen = match id {
        "close" => return Ok(true),
        "refresh" => Move::Inspect,
        "stop" => {
            let _ = core.send(Command::StopHandover { origin: flow.origin.clone(), account_change: false });
            return Ok(false);
        }
        "accept" if consent => Move::Accept { confirm_full_data: true },
        "decline" => Move::Decline,
        "freeze" if final_allowed => Move::Freeze { confirm_pause: true },
        "check" => Move::CheckDestination,
        "complete" | "retry_grant" if final_allowed => Move::Complete { confirm_stop_source: true },
        "download" => Move::Download { retry_export: false },
        "run" => Move::RunDestination,
        "cancel" => Move::Cancel,
        "setup_private" if flow.private_setup => Move::SetupPrivate,
        "setup" if !target.is_empty() => Move::Setup { target_url: target },
        "offer" if decoded(flow, &card).is_some() => Move::Offer { card },
        "accept" | "freeze" | "complete" => {
            return Err(ApiError::field("action", "Tick the box that confirms this first."))
        }
        _ => return Err(ApiError::field("action", "This button is not part of this step.")),
    };
    request(core, flow, chosen);
    Ok(false)
}

fn decoded(flow: &Handover, card: &str) -> Option<relay_protocol::handover::DestinationCard> {
    let pin = flow.host_authority.as_ref()?;
    crate::handover_client::decode_card(card, pin).ok()
}

/// `Update::Handover` for the account the dialog is about. Returns whether
/// the dialog changed.
pub(super) fn on_update(core: &mut Core, flow: &mut Handover, update: &Update) -> bool {
    match update {
        Update::Handover(view) => STATE.with(|state| state.borrow_mut().receive(view.clone())),
        Update::Connected { .. } | Update::Bootstrap(_) | Update::AccountLoginComplete { .. } => {
            if let Some(fresh) = snapshot(core, &flow.community) {
                *flow = fresh;
            }
            true
        }
        _ => false,
    }
}

/// egui `next_move_step`, word for word.
fn next_move_step(
    status: Option<&relay_protocol::handover::Status>,
    stage: Option<Stage>,
    on_target: bool,
    can_finish: bool,
) -> (&'static str, &'static str) {
    if stage == Some(Stage::Active) {
        return ("5. The new PC is hosting", "Keep Relay open on the new PC. The old host must stay retired.");
    }
    let Some(status) = status else {
        return ("1. Prepare the new PC", "On the new PC, open this community's Hosts settings, accept the Data copy role, and prepare a setup code. Send that code privately to the administrator on the old host.");
    };
    let Some(preparation) = &status.preparation else {
        return ("1. Prepare the new PC", "Prepare a setup code on the new PC, then paste it below on the administrator's PC. The current server keeps running; preparing a code does not copy its database.");
    };
    match preparation.phase {
        Phase::Offered if on_target => ("2. On the new PC: accept the full server data", "Your account was selected. Continue on the new PC and review the separate full-data consent below. Accepting the Data copy role alone does not authorize receiving all accounts, messages and files."),
        Phase::Offered => ("2. On the new PC: accept the move", "Ask the selected member to open this same Hosts page and accept the full server data. Then refresh the move status here."),
        Phase::Accepted if !can_finish => ("Preparation saved — final switch unavailable", "The current host still runs normally. The current server has not enabled the final switch. Keep this preparation and leave both databases in place."),
        Phase::Accepted => ("3. On the old host: pause and prepare the final copy", "An administrator must confirm the service pause below. Then the new PC downloads or resumes the final transfer. Chat and calls stay paused until the move completes or is cancelled before the grant."),
        Phase::Frozen if status.retired.is_some() => ("5. On the new PC: resume the granted host", "The old host has permanently stopped serving this community. On the new PC, refresh this page and choose Resume this PC as host. Relay validates its signed grant before activation; do not restart the old database."),
        Phase::Frozen if status.received.is_none() && on_target => ("4. On the new PC: receive the final copy", "On the new PC, choose Download or resume transfer below. Keep Relay open. Verification must complete before that PC can stand by for the final grant."),
        Phase::Frozen if status.received.is_none() => ("4. On the new PC: receive the final copy", "Ask the selected member to choose Download or resume transfer on this page. Refresh here after that PC has verified the complete copy."),
        Phase::Frozen if on_target => ("4. On the new PC: start standby and keep Relay open", "On the new PC, choose Start this PC and wait. The administrator then checks that PC's connection and generated media before permanently granting the move. This standby copy is not yet the active server."),
        Phase::Frozen => ("4. On the old host: check the new PC", "The new PC must choose Start this PC and wait. Then check its connection below. Finishing requires a fresh voice/video check and separate confirmation that the old host can never resume."),
    }
}

fn button(id: &str, label: &str, variant: Variant, enabled: bool) -> Action {
    Action::new(id, label, variant).enabled(enabled)
}

pub(super) fn view(flow: &Handover) -> FlowView {
    STATE.with(|state| draw(flow, &state.borrow()))
}

fn draw(flow: &Handover, state: &State) -> FlowView {
    let mut view = FlowView { title: "Move this community".into(), ..Default::default() };
    let blocks = &mut view.blocks;
    blocks.push(Block::Note {
        text: "Prepare another PC to host this community. The current host stays in charge until a completed move.".into(),
    });
    let busy = state.request.is_some();
    let status = state.view.as_ref().and_then(|v| v.status.as_ref());
    let preparation = status.and_then(|s| s.preparation.as_ref());
    let mine = preparation.is_some_and(|p| p.target_user_id == flow.user_id);
    let (step, instruction) =
        next_move_step(status, state.view.as_ref().map(|v| v.stage), mine, flow.finish_enabled);
    view.step = Some(step.into());
    blocks.push(Block::Text { text: instruction.into() });
    if let Some(error) = &state.error {
        blocks.push(Block::Error { text: error.clone() });
    }
    if let Some(v) = &state.view {
        if !v.finished {
            let text = match v.stage {
                Stage::Waiting => "Preparing the encrypted transfer…",
                Stage::Downloading => "Receiving the encrypted transfer…",
                Stage::Verifying => "Checking the complete server copy…",
                Stage::Ready => "This PC is standing by. Waiting for the old host to grant the move…",
                _ => "Checking the host…",
            };
            blocks.push(Block::Status { text: text.into(), busy: true });
        }
        if v.finished && v.stage == Stage::Checked {
            blocks.push(Block::Success { text: "The new host's connection check passed. Finishing the move runs a fresh check again.".into() });
        }
        if v.finished && v.stage == Stage::RecoveredGrant {
            blocks.push(Block::Note { text: "The old host is offline. Relay recovered and verified this PC's saved signed grant. The new host has not been started by this status check.".into() });
        }
        if v.stage == Stage::Active {
            blocks.push(Block::Success { text: "This PC is hosting the transferred community. Relay will resume it when the app starts again.".into() });
        }
        if v.total_parts > 0 {
            blocks.push(Block::Progress {
                value: v.parts as f32 / v.total_parts as f32,
                text: format!("{} / {} parts · {:.1} MiB", v.parts, v.total_parts, v.bytes as f64 / 1_048_576.0),
            });
        }
        if let Some(card) = &v.card {
            blocks.push(Block::Text { text: "Send this private setup code only to the community administrator. It contains the new connection invitation, but no login password or server data.".into() });
            blocks.push(Block::Code { text: card.clone(), copy: Some(card.clone()) });
        }
        if matches!(v.fault, Some(Fault::Integrity | Fault::Changed)) {
            blocks.push(Block::Warning {
                title: "This copy needs a new preparation".into(),
                text: "A damaged or changed export needs a new preparation. Refresh the status, then ask the administrator to cancel this ungranted move and prepare it again. Existing received data and keys are kept; do not replace that database manually.".into(),
            });
        }
    }
    let ready = !busy && state.error.is_none();
    if busy {
        view.actions.push(button("stop", "Stop on this PC", Variant::Secondary, true));
    }
    view.actions.push(button(
        "refresh",
        if status.is_some() { "Refresh move status" } else { "Check move status" },
        Variant::Secondary,
        !busy,
    ));
    let Some(status) = status else {
        return view;
    };
    match preparation {
        Some(p) => prepared(flow, state, &mut view, status, p, mine, ready),
        None if !busy && state.error.is_none() => unprepared(flow, state, &mut view),
        None => {}
    }
    view
}

fn prepared(
    flow: &Handover,
    state: &State,
    view: &mut FlowView,
    s: &relay_protocol::handover::Status,
    p: &relay_protocol::handover::Preparation,
    mine: bool,
    ready: bool,
) {
    let admin = flow.admin;
    let finish = flow.finish_enabled;
    let blocks = &mut view.blocks;
    if admin || mine {
        blocks.push(Block::Note { text: "Relay keeps you signed in to this community on this PC until you sign out, so you can continue the move after a restart.".into() });
    }
    let name = flow.members.iter().find(|(id, _)| *id == p.target_user_id).map(|(_, n)| n.as_str()).unwrap_or("The selected member");
    blocks.push(Block::Text { text: format!("New host: {name}") });
    match p.phase {
        Phase::Offered => {
            blocks.push(Block::Text { text: "Waiting for the new host to accept.".into() });
            if mine {
                blocks.push(Block::Warning {
                    title: "This PC would hold the whole community".into(),
                    text: "Hosting gives this PC the whole community database, including accounts, history and files. End-to-end encrypted content stays encrypted. This is broader access than keeping a member copy.".into(),
                });
                view.fields.push(Field::Check {
                    id: "consent".into(),
                    label: "I agree to receive and host the full community data on this PC.".into(),
                    description: None,
                    value: state.consent,
                });
                view.actions.push(button("decline", "Decline", Variant::Secondary, ready));
                view.actions.push(button("accept", "Accept full server data", Variant::Primary, ready && state.consent));
            }
        }
        Phase::Accepted => {
            blocks.push(Block::Text { text: "The new host has accepted. Chat and calls can continue on the current host.".into() });
            if admin && finish {
                blocks.push(Block::Note { text: "Pausing stops chat and calls while the final copy is transferred. The old host can resume until you permanently grant the move.".into() });
                view.fields.push(Field::Check {
                    id: "pause_consent".into(),
                    label: "I agree to pause this community for the final transfer.".into(),
                    description: None,
                    value: state.pause_consent,
                });
                view.actions.push(button("freeze", "Pause and prepare final transfer", Variant::Primary, ready && state.pause_consent));
            } else if finish {
                blocks.push(Block::Note { text: "Waiting for an administrator to pause this community for the final transfer.".into() });
            } else {
                blocks.push(Block::Note { text: "The current server has not enabled the final switch.".into() });
            }
        }
        Phase::Frozen => {
            if s.retired.is_some() {
                blocks.push(Block::Text { text: "The old host has granted this move and cannot resume hosting.".into() });
            } else {
                blocks.push(Block::Warning { title: "Chat and calls are stopped".into(), text: "The old host is paused for this move.".into() });
            }
            if s.received.is_some() && s.retired.is_none() {
                blocks.push(Block::Text { text: "The complete copy has been verified. The selected new host must keep Relay open and choose Start this PC and wait.".into() });
                if admin {
                    view.actions.push(button("check", "Check new host connection", Variant::Secondary, ready));
                    if finish {
                        view.blocks.push(Block::Warning {
                            title: "This cannot be undone".into(),
                            text: "Permanently granting the move prevents this old host from serving the community again. Cancelling or restoring a backup cannot undo it.".into(),
                        });
                        view.fields.push(Field::Check {
                            id: "stop_consent".into(),
                            label: "I understand: permanently stop the old host and transfer authority.".into(),
                            description: None,
                            value: state.stop_consent,
                        });
                        let checked = state.view.as_ref().is_some_and(|v| v.finished && v.stage == Stage::Checked);
                        view.actions.push(button("complete", "Finish move", Variant::Danger, ready && checked && state.stop_consent));
                    } else {
                        view.blocks.push(Block::Note { text: "The final switch is disabled on this server. You can check a prepared new host's connection.".into() });
                    }
                }
            }
            if admin && finish && s.retired.is_some() {
                view.actions.push(button("retry_grant", "Retry grant delivery", Variant::Secondary, ready));
            }
            if mine && s.retired.is_none() {
                view.actions.push(button("download", "Download or resume transfer", Variant::Primary, ready));
            }
            if mine && s.received.is_some() && state.view.as_ref().is_none_or(|v| v.stage != Stage::Active) {
                view.blocks.push(Block::Note {
                    text: if crate::iroh_route::is_iroh(&p.target_url) {
                        "Uses this PC's own private invitation and voice/video service. Keep Relay open while the old host completes the move."
                    } else {
                        "Uses this PC's own voice/video service and its configured HTTPS address."
                    }
                    .into(),
                });
                let label = if s.retired.is_some() { "Resume this PC as host" } else { "Start this PC and wait" };
                view.actions.push(button("run", label, Variant::Primary, ready));
            }
        }
    }
    if (admin || mine) && s.retired.is_none() {
        let label = if p.phase == Phase::Frozen { "Cancel move and resume old host" } else { "Cancel move" };
        view.actions.insert(0, button("cancel", label, Variant::Danger, ready));
    }
}

fn unprepared(flow: &Handover, state: &State, view: &mut FlowView) {
    view.blocks.push(Block::Text { text: "On the new PC, accept the Data copy role under Hosts first. Then prepare that PC and send its setup code to the administrator.".into() });
    if flow.private_setup {
        view.blocks.push(Block::Note { text: "Create this PC's own private invitation without starting a community or receiving its data.".into() });
        view.actions.push(button("setup_private", "Prepare private setup code", Variant::Secondary, true));
    }
    view.fields.push(Field::Text {
        id: "target_url".into(),
        label: "Or use an existing HTTPS address for the new host".into(),
        value: state.target_url.clone(),
        placeholder: Some("https://…".into()),
        max: Some(2048),
        error: None,
    });
    view.actions.push(button("setup", "Prepare this PC", Variant::Secondary, !state.target_url.trim().is_empty()));
    if flow.admin {
        view.fields.push(Field::Text {
            id: "invitation".into(),
            label: "Setup code from the new host".into(),
            value: state.invitation.clone(),
            placeholder: None,
            max: Some(8192),
            error: None,
        });
        // A signed code binds the offer to the same source host and the
        // chosen member. The server independently enforces roles.
        let card = decoded(flow, &state.invitation);
        if let Some(card) = &card {
            if let Some((_, name)) = flow.members.iter().find(|(id, _)| *id == card.body.user_id) {
                view.blocks.push(Block::Success {
                    text: if crate::iroh_route::is_iroh(&card.body.target_url) {
                        format!("Ask {name} to host this community on their PC, over its own private connection.")
                    } else {
                        format!("Ask {name} to host at {}", card.body.target_url)
                    },
                });
            }
        }
        view.actions.push(button("offer", "Ask this member to host", Variant::Primary, card.is_some()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin(user: &str) -> CommandOrigin {
        CommandOrigin { url: "https://source.example".into(), server_id: "community".into(), user_id: user.into() }
    }

    fn flow() -> Handover {
        Handover {
            community: "community".into(),
            origin: origin("member"),
            admin: true,
            user_id: "member".into(),
            members: vec![],
            host_authority: None,
            private_setup: true,
            finish_enabled: false,
        }
    }

    #[test]
    fn late_answers_for_another_account_or_request_are_dropped() {
        let mut state = State { owner: Some(origin("member")), request: Some(7), ..State::default() };
        let mut view = crate::handover_client::Job::failure(origin("other"), 7, Fault::Connection);
        assert!(!state.receive(view.clone()));
        view.origin.user_id = "member".into();
        view.request_id = 6;
        assert!(!state.receive(view.clone()));
        view.request_id = 7;
        assert!(state.receive(view));
        assert!(state.request.is_none() && state.error.is_some());
    }

    #[test]
    fn grant_retry_cannot_skip_host_checks_or_permanent_stop_consent() {
        let final_step = |id, retired, checked, consent|
            final_action_allowed(id, Phase::Frozen, true, retired, checked, true, consent);
        assert!(!final_step("retry_grant", false, false, false));
        assert!(!final_step("retry_grant", false, true, true));
        assert!(final_step("retry_grant", true, false, false));
        assert!(!final_step("complete", false, false, true));
        assert!(!final_step("complete", false, true, false));
        assert!(final_step("complete", false, true, true));
        assert!(!final_action_allowed("freeze", Phase::Accepted, false, false, false, false, false));
        assert!(final_action_allowed("freeze", Phase::Accepted, false, false, false, true, false));
    }

    #[test]
    fn before_any_status_only_the_check_is_offered() {
        let view = draw(&flow(), &State::default());
        assert_eq!(view.step.as_deref(), Some("1. Prepare the new PC"));
        let ids: Vec<_> = view.actions.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["refresh"]);
    }

    #[test]
    fn a_running_request_can_be_stopped_and_blocks_a_new_check() {
        let state = State { request: Some(3), ..State::default() };
        let view = draw(&flow(), &state);
        assert!(view.actions.iter().any(|a| a.id == "stop" && a.enabled));
        assert!(view.actions.iter().any(|a| a.id == "refresh" && !a.enabled));
    }
}
