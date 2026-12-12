//! The Hosts panel (`panel: "hosts"`, row R43) in Server settings: the egui
//! Hosts page (`host_ui.rs`) as a Rust panel. Who runs the community, what
//! happens if the host goes offline, how the host may change, your own host
//! roles, every member with an offer and whether their machine is ready, and
//! asking a member to help host.
//!
//! The same rules as egui: only an answer that `host_ui::validate` accepts for
//! this community, account and server session is shown; a failed refresh
//! keeps the last copy marked as possibly out of date and pauses changes.
//! Keeping a copy on this PC and moving the community to another host run in
//! the classic window for now, and the panel says so.

use super::super::{media, Core};
use crate::app::host_ui;
use crate::network::{AdminMethod, Command, CommandOrigin, Update};
use crate::relay_web::panel::{Action, Badge, Block, Choice, Field, PanelView, Row, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::host_switch::{SwitchMode, SwitchPolicy, SUSTAIN_MS};
use relay_protocol::hosting::{self, CandidateState, HostRole, HostingView, Verdict};
use relay_protocol::Bootstrap;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

pub(super) const PANEL: &str = "hosts";
const CAPABILITY: &str = "hosting-v1";

/// A failed request. A failed load makes what is shown possibly stale.
struct Failure {
    loading: bool,
    message: String,
}

#[derive(Default)]
struct Hosts {
    guild_id: Option<String>,
    /// The last answer that passed validation, with the account it belongs to.
    view: Option<(CommandOrigin, HostingView)>,
    loaded: Option<Instant>,
    failure: Option<Failure>,
    /// The request on its way, and whether it is a change (not a load).
    pending: Option<(u64, bool)>,
    notice: Option<String>,
    switch_draft: Option<(u64, SwitchPolicy)>,
    accept: Option<(u64, [bool; 2])>,
    offer_member: String,
    offer_roles: [bool; 2],
}

thread_local! {
    static HOSTS: RefCell<HashMap<String, Hosts>> = RefCell::new(HashMap::new());
}

/// What the Hosts tab last loaded says about finishing a move (egui
/// `hosting_view().abilities.planned_handover`); false until it loaded.
pub(super) fn planned_handover(bootstrap: &Bootstrap) -> bool {
    HOSTS.with(|hosts| {
        hosts
            .borrow()
            .get(&scope(bootstrap))
            .and_then(|state| state.view.as_ref())
            .is_some_and(|(_, view)| view.abilities.planned_handover)
    })
}

fn scope(bootstrap: &Bootstrap) -> String {
    format!("{}|{}", bootstrap.server_id, bootstrap.user.id)
}

fn role_index(role: HostRole) -> usize {
    match role {
        HostRole::Replica => 0,
        HostRole::VoiceGateway => 1,
    }
}

fn role_id(role: HostRole) -> &'static str {
    match role {
        HostRole::Replica => "replica",
        HostRole::VoiceGateway => "voice_gateway",
    }
}

fn role_of(id: &str) -> Option<HostRole> {
    HostRole::ALL.into_iter().find(|role| role_id(*role) == id)
}

fn picked(flags: &[bool; 2]) -> Vec<HostRole> {
    HostRole::ALL.into_iter().filter(|role| flags[role_index(*role)]).collect()
}

fn badge(verdict: Verdict) -> Badge {
    let tone = match verdict {
        Verdict::Green => "good",
        Verdict::Red => "bad",
        Verdict::Yellow => "warn",
        Verdict::Unknown => "neutral",
    };
    Badge { text: verdict.word().into(), tone }
}

fn mode_id(mode: SwitchMode) -> &'static str {
    match mode {
        SwitchMode::KeepCurrent => "keep",
        SwitchMode::UseThisHost => "use",
        SwitchMode::Automatic => "automatic",
    }
}

fn member_name(bootstrap: &Bootstrap, id: &str) -> Option<String> {
    let member = bootstrap.members.iter().find(|member| member.id == id)?;
    let name = member.profile.display_name.trim();
    Some(if name.is_empty() { member.username.clone() } else { name.to_owned() })
}

/// The administrator's draft for this revision, or the saved policy.
fn draft(state: &Hosts, view: &HostingView) -> SwitchPolicy {
    state
        .switch_draft
        .as_ref()
        .filter(|(revision, _)| *revision == view.revision)
        .map(|(_, policy)| policy.clone())
        .unwrap_or_else(|| view.switching.clone())
}

fn accepted_flags(state: &Hosts, view: &HostingView) -> [bool; 2] {
    if let Some((revision, flags)) = state.accept {
        if revision == view.revision {
            return flags;
        }
    }
    let mut flags = [false; 2];
    if let Some(mine) = view.candidates.iter().find(|c| c.candidate.user_id == view.you) {
        for role in &mine.candidate.accepted {
            flags[role_index(*role)] = true;
        }
    }
    flags
}

fn view(bootstrap: &Bootstrap, url: &str, state: &Hosts, gateways_on: bool) -> PanelView {
    let mut sections = Vec::new();
    let mut top = Section::new("relay-hosts", "Running now", Some("Who runs this community, and who has agreed to help."));
    let movable = bootstrap.capabilities.iter().any(|c| c == "handover-preparation-v1");
    if movable {
        top.actions.push(Action::new("move", "Move this community…", Variant::Secondary).opens_flow("handover"));
    }
    if bootstrap.host_paused {
        top.blocks.push(Block::Warning {
            title: "Hosting is paused".into(),
            text: "This community is being moved to another host. Open the move to finish or cancel it.".into(),
        });
        return PanelView { sections: vec![top], ..Default::default() };
    }
    if let Some(notice) = &state.notice {
        top.blocks.push(Block::Success { text: notice.clone() });
    }
    let pending = state.pending.is_some();
    let stale = state.failure.as_ref().is_some_and(|failure| failure.loading);
    let busy = pending || stale;
    if let Some(failure) = &state.failure {
        let text = if failure.loading {
            let age = state.loaded.map(|at| format!(" from {} s ago", at.elapsed().as_secs())).unwrap_or_default();
            if state.view.is_some() {
                format!("Could not refresh: {} Showing the last copy{age}. It may be out of date, so changes are paused.", failure.message)
            } else {
                format!("Relay could not load the host settings. {}", failure.message)
            }
        } else {
            format!("Your change was not saved: {}", failure.message)
        };
        top.blocks.push(Block::Error { text });
    }
    let refresh = Action::new("refresh", if state.view.is_none() && state.failure.is_some() { "Retry" } else { "Refresh" }, Variant::Secondary).enabled(!pending);
    let Some((_, view)) = &state.view else {
        if pending {
            top.blocks.push(Block::Status { text: "Loading host settings…".into(), busy: true });
        }
        top.actions.push(refresh);
        return PanelView { sections: vec![top], ..Default::default() };
    };

    // Running now.
    top.blocks.push(Block::Text { text: format!("{} is the host. It is the only machine that accepts changes.", view.active_host.name) });
    top.blocks.push(Block::Note {
        text: match crate::connection_path::latest(url) {
            Some(report) => format!("Your connection to this host: {}", report.headline()),
            None => "Your connection to this host has not been measured yet.".into(),
        },
    });
    top.blocks.push(Block::Text {
        text: if view.abilities.planned_handover {
            "Choose who can help with data copies or local voice gateways. Each member must accept their role and enable the work separately. Use Move this community to hand hosting to a prepared member."
        } else {
            "Choose who can help with data copies or local voice gateways. Each member must accept their role and enable the work separately. Community handover is not available yet."
        }
        .into(),
    });
    top.actions.push(refresh);
    sections.push(top);

    // If the host goes offline.
    let mut offline = Section::new(
        "relay-hosts-offline",
        "If the host goes offline",
        Some("Takeover protection pauses changes during setup. Once enabled, changes need confirmation from a co-host and stop while both co-hosts are offline."),
    );
    let verdict = host_ui::takeover_verdict(&view.takeover);
    let status = format!("{}: {}", verdict.word(), view.takeover.text());
    offline.blocks.push(match verdict {
        Verdict::Green => Block::Success { text: status },
        Verdict::Red => Block::Error { text: status },
        Verdict::Yellow => Block::Warning { title: verdict.word().into(), text: view.takeover.text() },
        Verdict::Unknown => Block::Text { text: view.takeover.text() },
    });
    offline.blocks.push(Block::Note {
        text: format!(
            "An approved co-host with an up-to-date full copy continues the community after the host has been silent for {} seconds, but only when 2 of 3 approved copies agree. Nobody has to approve anything during the outage, and two hosts can never accept changes at the same time.",
            hosting::TAKEOVER_SILENCE_SECONDS
        ),
    });
    let steps = &view.takeover_setup;
    if !steps.is_empty() && steps.iter().any(|step| !step.done) {
        for step in steps {
            offline.rows.push(Row {
                id: format!("step:{}", step.what),
                title: step.what.clone(),
                meta: Some(step.text.clone()),
                badge: Some(Badge { text: if step.done { "Done" } else { "Not yet" }.into(), tone: if step.done { "good" } else { "neutral" } }),
                actions: Vec::new(),
            });
        }
    }
    let ready_to_arm = steps.len() >= 4 && steps[..steps.len() - 2].iter().all(|step| step.done) && !steps.last().is_some_and(|step| step.done);
    if view.can_manage && ready_to_arm {
        offline.actions.push(
            Action::new("arm", "Turn on takeover protection", Variant::Primary).enabled(!busy).confirm(
                "Turn on takeover protection?",
                "Changes pause for a few minutes while both co-hosts install the same copy. Afterwards every change waits for a co-host to confirm it, and changes stop while both co-hosts are offline.",
                "Turn on",
                None,
            ),
        );
    }
    sections.push(offline);
    if !view.outage.is_empty() {
        let mut outage = Section::new("relay-hosts-outage", "What members can still do if the host disappears now", None);
        outage.advanced = true;
        for row in &view.outage {
            outage.rows.push(Row {
                id: format!("outage:{}", row.what),
                title: row.what.clone(),
                meta: Some(row.text.clone()),
                badge: Some(badge(if row.available { Verdict::Green } else { Verdict::Unknown })),
                actions: Vec::new(),
            });
        }
        sections.push(outage);
    }

    // Choosing the host.
    let mut choosing = Section::new("relay-hosts-switching", "Choosing the host", None);
    if !view.host_ranking.is_empty() {
        choosing.blocks.push(Block::Note { text: "Best machine to host, by measurement".into() });
        for line in host_ui::host_ranking_lines(&view.host_ranking) {
            choosing.blocks.push(Block::Text { text: line });
        }
    }
    if !view.switch_advice.is_empty() {
        choosing.blocks.push(Block::Note { text: view.switch_advice.clone() });
    }
    let mut dirty = false;
    if view.can_manage {
        let policy = draft(state, view);
        let approved: Vec<(String, String)> = view
            .candidates
            .iter()
            .filter(|c| c.candidate.holds(HostRole::Replica))
            .map(|c| (c.candidate.user_id.clone(), c.name.clone()))
            .collect();
        let choice = |value: &str, label: &str| Choice { value: value.into(), label: label.into(), description: None, disabled: false };
        choosing.fields.push(Field::Select {
            id: "switch_mode".into(),
            label: "How the host may change".into(),
            value: mode_id(policy.mode).into(),
            options: vec![
                choice("keep", "Keep the current host"),
                choice("use", "Choose a specific host"),
                choice("automatic", "Allow automatic switching"),
            ],
        });
        if policy.mode == SwitchMode::UseThisHost {
            let mut options = vec![Choice { value: String::new(), label: "Choose an approved host".into(), description: None, disabled: true }];
            options.extend(approved.iter().map(|(id, name)| choice(id, name)));
            choosing.fields.push(Field::Select {
                id: "switch_preferred".into(),
                label: "Host".into(),
                value: policy.preferred.clone().unwrap_or_default(),
                options,
            });
        }
        choosing.blocks.push(Block::Note {
            text: format!(
                "Automatic switching moves only to an approved host that is clearly better on every measured aspect for {} minutes, and at most once an hour. One good ping is never enough.",
                SUSTAIN_MS / 60_000
            ),
        });
        if approved.is_empty() {
            choosing.blocks.push(Block::Note { text: "No member holds an approved data copy yet, so no backup can be chosen.".into() });
        } else {
            for (id, name) in &approved {
                choosing.fields.push(Field::Check {
                    id: format!("standby:{id}"),
                    label: format!("Standby host: {name}"),
                    description: None,
                    value: policy.backups.contains(id),
                });
            }
        }
        dirty = policy != view.switching;
        choosing.actions.push(Action::new("save", "Save choice", Variant::Primary).enabled(dirty && policy.validate().is_ok() && !busy));
    } else {
        choosing.blocks.push(Block::Text {
            text: match view.switching.mode {
                SwitchMode::KeepCurrent => "The administrators keep the current host.",
                SwitchMode::UseThisHost => "The administrators asked to move to another approved host.",
                SwitchMode::Automatic => "Automatic switching between approved hosts is allowed.",
            }
            .into(),
        });
    }
    sections.push(choosing);

    // An offer for you.
    if let Some(mine) = view.candidates.iter().find(|c| c.candidate.user_id == view.you) {
        let waiting = !mine.candidate.waiting_for_acceptance().is_empty();
        let approved = mine.candidate.state == CandidateState::Approved;
        if waiting || approved {
            let title = if waiting { "An administrator asked you to help host" } else { "Your host roles" };
            let mut yours = Section::new("relay-hosts-yours", title, Some("Accepting starts nothing by itself. You can step down at any time."));
            let flags = accepted_flags(state, view);
            for role in &mine.candidate.offered {
                yours.fields.push(Field::Check {
                    id: format!("accept:{}", role_id(*role)),
                    label: role.label().into(),
                    description: Some(role.explanation().into()),
                    value: flags[role_index(*role)],
                });
            }
            yours.actions.push(Action::new("answer", "Save my answer", Variant::Primary).enabled(!busy && !picked(&flags).is_empty()));
            yours.actions.push(
                Action::new("step_down", if approved { "Step down" } else { "Decline" }, Variant::Secondary)
                    .enabled(!busy)
                    .confirm(if approved { "Step down?" } else { "Decline?" }, "You give up every host role in this community.", if approved { "Step down" } else { "Decline" }, None),
            );
            if mine.candidate.holds(HostRole::Replica) {
                yours.blocks.push(Block::Note {
                    text: "Keeping a copy of this community on this PC is set up from the classic Relay window for now.".into(),
                });
            }
            if mine.candidate.holds(HostRole::VoiceGateway) {
                yours.blocks.push(Block::Text {
                    text: "Your voice gateway role is accepted. Join a voice call with local voice gateways on to help people on your local network. Relay measures the whole path before using it; video is separate.".into(),
                });
                yours.actions.push(Action::new(
                    "voice_gateways",
                    if gateways_on { "Stop local voice gateways" } else { "Enable local voice gateways for calls" },
                    Variant::Secondary,
                ));
            }
            sections.push(yours);
        }
    }

    // Everyone with an offer.
    let mut candidates = Section::new("relay-hosts-candidates", "Host candidates", None);
    if view.candidates.is_empty() {
        candidates.blocks.push(Block::Note {
            text: if view.can_manage { "No one has been asked to host yet." } else { "No member holds a host role yet." }.into(),
        });
    }
    let mut readiness = Section::new("relay-hosts-ready", "Is each machine ready?", Some("A dimension no machine has measured is shown as Not measured, never as a guess."));
    readiness.advanced = true;
    for entry in &view.candidates {
        let roles = entry.candidate.offered.iter().map(|role| host_ui::role_status(entry, *role)).collect::<Vec<_>>().join(" · ");
        let open = matches!(entry.candidate.state, CandidateState::Pending | CandidateState::Approved);
        let mut actions = Vec::new();
        if view.can_manage && open {
            actions.push(
                Action::new("withdraw", "Withdraw roles", Variant::Danger)
                    .enabled(!busy)
                    .confirm("Withdraw roles?", &format!("{} loses every host role at once.", entry.name), "Withdraw", None),
            );
        }
        candidates.rows.push(Row {
            id: entry.candidate.user_id.clone(),
            title: entry.name.clone(),
            meta: Some(if roles.is_empty() { host_ui::state_word(entry.candidate.state).into() } else { roles }),
            badge: Some(Badge { text: host_ui::state_word(entry.candidate.state).into(), tone: if entry.candidate.state == CandidateState::Approved { "good" } else { "neutral" } }),
            actions,
        });
        for assessment in &entry.assessments {
            let details = assessment
                .dimensions
                .iter()
                .filter(|dimension| dimension.required)
                .map(|dimension| format!("{} · {}: {}", dimension.aspect.label(), dimension.verdict.word(), dimension.text))
                .collect::<Vec<_>>()
                .join("\n");
            readiness.rows.push(Row {
                id: format!("{}:{}", entry.candidate.user_id, assessment.task.label()),
                title: format!("{}: {}", entry.name, assessment.task.label()),
                meta: Some(if details.is_empty() { assessment.summary.clone() } else { format!("{}\n{details}", assessment.summary) }),
                badge: Some(badge(assessment.overall)),
                actions: Vec::new(),
            });
        }
    }
    sections.push(candidates);
    if !readiness.rows.is_empty() {
        sections.push(readiness);
    }

    // Ask a member.
    if view.can_manage {
        let mut offer = Section::new(
            "relay-hosts-offer",
            "Ask a member to help host",
            Some("The member must accept and enable their work separately. Adding a role needs a new answer; taking one away is immediate."),
        );
        let mut options = vec![Choice { value: String::new(), label: "Choose a member".into(), description: None, disabled: true }];
        options.extend(bootstrap.members.iter().map(|member| Choice {
            value: member.id.clone(),
            label: member_name(bootstrap, &member.id).unwrap_or_default(),
            description: None,
            disabled: false,
        }));
        offer.fields.push(Field::Select { id: "offer_member".into(), label: "Member".into(), value: state.offer_member.clone(), options });
        for role in HostRole::ALL {
            offer.fields.push(Field::Check {
                id: format!("offer:{}", role_id(role)),
                label: role.label().into(),
                description: Some(role.explanation().into()),
                value: state.offer_roles[role_index(role)],
            });
        }
        let ready = !state.offer_member.is_empty() && !picked(&state.offer_roles).is_empty();
        offer.actions.push(Action::new("offer", "Send offer", Variant::Primary).enabled(ready && !busy));
        sections.push(offer);
    }
    PanelView { sections, dirty, ..Default::default() }
}

fn chosen(core: &Core, community: Option<&str>) -> Result<(Bootstrap, String), ApiError> {
    let (bootstrap, url) = super::selected(core, community)
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    Ok((bootstrap.clone(), url.to_owned()))
}

fn gateways_on() -> bool {
    media::audio_settings().local_voice_gateways
}

/// Send one request. A refusal to send is that request's failure, shown on the
/// page; it is never retried by itself.
fn request(core: &mut Core, bootstrap: &Bootstrap, url: &str, state: &mut Hosts, method: AdminMethod, path: String, body: Value) -> Result<(), ApiError> {
    let change = !matches!(method, AdminMethod::Get);
    let origin = super::origin_of(bootstrap, url);
    let request_id = core.request_id();
    match core.on_server(&bootstrap.server_id, Command::Admin { origin, method, path, body, request_id }) {
        Ok(()) => {
            state.pending = Some((request_id, change));
            state.notice = None;
            // A load keeps an earlier failure visible until it answers.
            if change {
                state.failure = None;
            }
            Ok(())
        }
        Err(refused) => {
            let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.").to_owned();
            state.failure = Some(Failure { loading: !change, message });
            Ok(())
        }
    }
}

fn load(core: &mut Core, bootstrap: &Bootstrap, url: &str, state: &mut Hosts) -> Result<(), ApiError> {
    request(core, bootstrap, url, state, AdminMethod::Get, "/api/hosting".into(), Value::Null)
}

fn with_state(
    core: &mut Core,
    community: Option<&str>,
    run: impl FnOnce(&mut Core, &Bootstrap, &str, &mut Hosts) -> Result<(), ApiError>,
) -> Result<PanelView, ApiError> {
    let (bootstrap, url) = chosen(core, community)?;
    if !bootstrap.capabilities.iter().any(|c| c == CAPABILITY) {
        let mut section = Section::new("relay-hosts", "Hosts", None);
        section.blocks.push(Block::Note { text: "This server does not support host roles. Update the server to use them.".into() });
        return Ok(PanelView { sections: vec![section], ..Default::default() });
    }
    let key = scope(&bootstrap);
    let mut state = HOSTS.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
    // A view from another account or community is never shown.
    let origin = super::origin_of(&bootstrap, &url);
    if state.view.as_ref().is_some_and(|(owner, _)| *owner != origin) {
        state.view = None;
    }
    let result = run(core, &bootstrap, &url, &mut state);
    let view = view(&bootstrap, &url, &state, gateways_on());
    HOSTS.with(|all| all.borrow_mut().insert(key, state));
    result.map(|()| view)
}

pub(super) fn get(core: &mut Core, community: Option<&str>, guild_id: Option<&str>) -> Result<PanelView, ApiError> {
    let guild_id = guild_id.map(str::to_owned);
    with_state(core, community, |core, bootstrap, url, state| {
        state.guild_id = guild_id;
        // Load by itself only once: after a failure the page waits for Retry.
        if state.view.is_none() && state.failure.is_none() && state.pending.is_none() && !bootstrap.host_paused {
            load(core, bootstrap, url, state)?;
        }
        Ok(())
    })
}

pub(super) fn input(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default().to_owned();
    let value = params.get("value").cloned().unwrap_or(Value::Null);
    with_state(core, community, |_, _, _, state| {
        let text = value.as_str().unwrap_or_default().to_owned();
        let on = value.as_bool().unwrap_or(false);
        if let Some(role) = field.strip_prefix("offer:").and_then(role_of) {
            state.offer_roles[role_index(role)] = on;
            return Ok(());
        }
        if field == "offer_member" {
            state.offer_member = text;
            return Ok(());
        }
        let Some((_, view)) = &state.view else {
            return Err(ApiError::field(&field, "The host settings are not loaded."));
        };
        let view = view.clone();
        if let Some(role) = field.strip_prefix("accept:").and_then(role_of) {
            let mut flags = accepted_flags(state, &view);
            flags[role_index(role)] = on;
            state.accept = Some((view.revision, flags));
            return Ok(());
        }
        let mut policy = draft(state, &view);
        match field.as_str() {
            "switch_mode" => {
                policy.mode = match text.as_str() {
                    "keep" => SwitchMode::KeepCurrent,
                    "use" => SwitchMode::UseThisHost,
                    "automatic" => SwitchMode::Automatic,
                    _ => return Err(ApiError::field("switch_mode", "Choose one of the options.")),
                };
                if policy.mode != SwitchMode::UseThisHost {
                    policy.preferred = None;
                }
            }
            "switch_preferred" => policy.preferred = Some(text),
            other => {
                let Some(id) = other.strip_prefix("standby:") else {
                    return Err(ApiError::field("field", "Unknown setting."));
                };
                policy.backups.retain(|backup| backup != id);
                if on {
                    policy.backups.push(id.to_owned());
                }
            }
        }
        state.switch_draft = Some((view.revision, policy));
        Ok(())
    })
}

pub(super) fn action(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default().to_owned();
    let row = params.get("row").and_then(Value::as_str).map(str::to_owned);
    with_state(core, community, |core, bootstrap, url, state| {
        if state.pending.is_some() {
            return Err(ApiError::field("action", "Wait for the current step."));
        }
        if action == "refresh" {
            return load(core, bootstrap, url, state);
        }
        if action == "voice_gateways" {
            let mut settings = media::audio_settings();
            settings.local_voice_gateways = !settings.local_voice_gateways;
            return media::apply_audio(settings).map_err(|error| ApiError::field("action", error));
        }
        if state.failure.as_ref().is_some_and(|failure| failure.loading) {
            return Err(ApiError::field("action", "Refresh first: what is shown may be out of date."));
        }
        let Some((_, view)) = state.view.clone() else {
            return Err(ApiError::field("action", "The host settings are not loaded."));
        };
        let (method, path, body) = match action.as_str() {
            "arm" => (AdminMethod::Post, "/api/hosting/takeover/arm".to_owned(), Value::Null),
            "discard" => {
                state.switch_draft = None;
                return Ok(());
            }
            "save" => {
                let policy = draft(state, &view);
                policy.validate().map_err(|error| ApiError::field("switch_mode", error))?;
                (AdminMethod::Post, "/api/hosting/switching".to_owned(), json!(policy))
            }
            "answer" => (AdminMethod::Post, "/api/hosting/answer".to_owned(), json!({"accepted": picked(&accepted_flags(state, &view))})),
            "step_down" => (AdminMethod::Post, "/api/hosting/answer".to_owned(), json!({"accepted": []})),
            "withdraw" => {
                let user = row.clone().filter(|user| view.candidates.iter().any(|c| &c.candidate.user_id == user));
                let user = user.ok_or_else(|| ApiError::field("row", "Choose a member from the list."))?;
                (AdminMethod::Delete, format!("/api/hosting/candidates/{user}"), Value::Null)
            }
            "offer" => {
                let roles = picked(&state.offer_roles);
                if state.offer_member.is_empty() || roles.is_empty() {
                    return Err(ApiError::field("offer_member", "Choose a member and at least one role."));
                }
                (AdminMethod::Post, "/api/hosting/offers".to_owned(), json!({"user_id": state.offer_member, "roles": roles}))
            }
            _ => return Err(ApiError::field("action", "Unknown button.")),
        };
        request(core, bootstrap, url, state, method, path, body)
    })
}

fn redraw(core: &mut Core, key: &str) {
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let Some(bootstrap) = core.server(&server_id).cloned() else { return };
    let url = core.server_url(&server_id).unwrap_or_default().to_owned();
    let found = HOSTS.with(|all| all.borrow().get(key).map(|state| (view(&bootstrap, &url, state, gateways_on()), state.guild_id.clone())));
    if let Some((view, guild_id)) = found {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", super::panels::event(PANEL, guild_id.as_deref(), &view)).to_json());
    }
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let (request_id, answer) = match update {
        Update::AdminResult { request_id, data } => (*request_id, Ok(data)),
        Update::RequestFailed { request_id, error } => (*request_id, Err(error)),
        _ => return,
    };
    let Some(key) = HOSTS.with(|all| {
        all.borrow().iter().find(|(_, state)| state.pending.is_some_and(|(id, _)| id == request_id)).map(|(key, _)| key.clone())
    }) else {
        return;
    };
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let bootstrap = core.server(&server_id).cloned();
    let url = core.server_url(&server_id).map(str::to_owned);
    HOSTS.with(|all| {
        let mut all = all.borrow_mut();
        let Some(state) = all.get_mut(&key) else { return };
        let Some((_, change)) = state.pending.take() else { return };
        let data = match answer {
            Err(error) => {
                state.failure = Some(Failure { loading: !change, message: error.clone() });
                return;
            }
            Ok(data) => data,
        };
        let (Some(bootstrap), Some(url)) = (bootstrap, url) else { return };
        if let Ok(urls) = serde_json::from_value::<Vec<String>>(data.get("standby_urls").cloned().unwrap_or(Value::Null)) {
            // Remembered only when announced; a view without them erases nothing.
            if !urls.is_empty() {
                let _ = crate::host_route::takeover::remember(&bootstrap.server_id, &urls);
            }
        }
        let origin = super::origin_of(&bootstrap, &url);
        match host_ui::validate(data, &origin, &bootstrap.instance_id) {
            Ok(view) => {
                state.view = Some((origin, view));
                state.loaded = Some(Instant::now());
                state.failure = None;
                if change {
                    state.notice = Some("Host settings saved.".into());
                    state.switch_draft = None;
                    state.accept = None;
                    state.offer_member.clear();
                    state.offer_roles = [false; 2];
                }
            }
            Err(message) => {
                // The change may have happened although its answer is unusable.
                let message = if change {
                    format!("{message} Your change may or may not have been saved, so refresh before changing anything else.")
                } else {
                    message
                };
                state.failure = Some(Failure { loading: true, message });
            }
        }
    });
    redraw(core, &key);
}

#[cfg(test)]
mod tests {
    use super::*;
    use relay_protocol::hosting::{Abilities, ActiveHost, Candidate, CandidateView};

    fn hosting_view(can_manage: bool, candidates: Vec<CandidateView>) -> HostingView {
        HostingView {
            schema: hosting::SCHEMA,
            revision: 3,
            active_host: ActiveHost { name: "Ben".into(), instance_id: "i".into() },
            abilities: Abilities { planned_handover: false, unexpected_takeover: false },
            you: "me".into(),
            can_manage,
            candidates,
            takeover: Default::default(),
            switching: Default::default(),
            switch_advice: String::new(),
            outage: Vec::new(),
            standby_urls: Vec::new(),
            takeover_setup: Vec::new(),
            host_ranking: Vec::new(),
        }
    }

    fn candidate(user: &str, state: CandidateState, offered: Vec<HostRole>, accepted: Vec<HostRole>) -> CandidateView {
        CandidateView {
            candidate: Candidate { user_id: user.into(), state, offered, accepted, offered_by: "admin".into(), updated_ms: 0 },
            name: user.to_uppercase(),
            assessments: Vec::new(),
        }
    }

    fn origin() -> CommandOrigin {
        CommandOrigin { url: "http://h".into(), server_id: "s".into(), user_id: "me".into() }
    }

    fn ids(view: &PanelView) -> Vec<String> {
        view.sections.iter().map(|section| section.id.clone()).collect()
    }

    #[test]
    fn a_failed_refresh_keeps_the_last_copy_and_pauses_changes() {
        let mut state = Hosts { view: Some((origin(), hosting_view(true, Vec::new()))), ..Default::default() };
        state.failure = Some(Failure { loading: true, message: "Offline.".into() });
        let shown = view(&Bootstrap::default(), "http://h", &state, false);
        assert!(matches!(&shown.sections[0].blocks[0], Block::Error { text } if text.contains("changes are paused")));
        let offer = shown.sections.iter().find(|s| s.id == "relay-hosts-offer").unwrap();
        assert!(offer.actions.iter().all(|action| !action.enabled));
    }

    #[test]
    fn members_see_their_offer_and_managers_see_withdraw() {
        let pending = candidate("me", CandidateState::Pending, vec![HostRole::Replica], Vec::new());
        let state = Hosts { view: Some((origin(), hosting_view(false, vec![pending.clone()]))), ..Default::default() };
        let shown = view(&Bootstrap::default(), "http://h", &state, false);
        assert!(ids(&shown).contains(&"relay-hosts-yours".to_owned()));
        assert!(!ids(&shown).contains(&"relay-hosts-offer".to_owned()));
        let candidates = shown.sections.iter().find(|s| s.id == "relay-hosts-candidates").unwrap();
        assert!(candidates.rows[0].actions.is_empty());

        let mut other = pending;
        other.candidate.user_id = "friend".into();
        let state = Hosts { view: Some((origin(), hosting_view(true, vec![other]))), ..Default::default() };
        let shown = view(&Bootstrap::default(), "http://h", &state, false);
        let candidates = shown.sections.iter().find(|s| s.id == "relay-hosts-candidates").unwrap();
        assert_eq!(candidates.rows[0].actions[0].id, "withdraw");
        assert!(candidates.rows[0].actions[0].confirm.is_some());
    }

    #[test]
    fn a_changed_switching_choice_marks_the_page_unsaved() {
        let approved = candidate("friend", CandidateState::Approved, vec![HostRole::Replica], vec![HostRole::Replica]);
        let mut state = Hosts { view: Some((origin(), hosting_view(true, vec![approved]))), ..Default::default() };
        assert!(!view(&Bootstrap::default(), "http://h", &state, false).dirty);
        state.switch_draft = Some((3, SwitchPolicy { mode: SwitchMode::Automatic, preferred: None, backups: vec!["friend".into()] }));
        let shown = view(&Bootstrap::default(), "http://h", &state, false);
        assert!(shown.dirty);
        // A draft for an older revision is dropped, not saved over a newer roster.
        state.switch_draft = Some((2, SwitchPolicy { mode: SwitchMode::Automatic, preferred: None, backups: Vec::new() }));
        assert!(!view(&Bootstrap::default(), "http://h", &state, false).dirty);
    }

    #[test]
    fn a_paused_host_shows_only_why() {
        let mut bootstrap = Bootstrap::default();
        bootstrap.host_paused = true;
        let state = Hosts { view: Some((origin(), hosting_view(true, Vec::new()))), ..Default::default() };
        assert_eq!(view(&bootstrap, "http://h", &state, false).sections.len(), 1);
    }
}
