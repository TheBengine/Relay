//! The Hosts panel (`panel: "hosts"`, row R43) in Server settings: the egui
//! Hosts page (`host_ui.rs`) as a Rust panel. Who runs the community, what
//! happens if the host goes offline, how the host may change, your own host
//! roles, every member with an offer and whether their machine is ready, and
//! asking a member to help host.
//!
//! The same rules as egui: only an answer that `host_ui::validate` accepts for
//! this community, account and server session is shown; a failed refresh
//! keeps the last copy marked as possibly out of date and pauses changes.
//! Keeping a replica copy of this community on this PC runs directly from this
//! panel once the Replica role is accepted.

use super::super::{media, Core};
use crate::host_status as host_ui;
use crate::network::{AdminMethod, Command, CommandOrigin, ReplicaTokenAction, ReplicaTokenOutcome, Update};
use crate::relay_web::panel::{Action, Badge, Block, Choice, Field, PanelView, Row, Section, Variant};
use crate::replica_copy::{self as copy, Choice as ReplicaChoice, Controller as ReplicaController, Fault as ReplicaFault, Phase as ReplicaPhase, Tone as ReplicaTone, View as ReplicaView};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::host_switch::{SwitchMode, SwitchPolicy, SUSTAIN_MS};
use relay_protocol::hosting::{self, CandidateState, HostRole, HostingView, Verdict};
use relay_protocol::Bootstrap;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

pub(super) const PANEL: &str = "hosts";
const CAPABILITY: &str = "hosting-v1";

enum ReplicaPending {
    Mint { request_id: u64, choice: ReplicaChoice },
    Stop { request_id: u64 },
}

#[derive(Default)]
struct ReplicaState {
    controller: Option<ReplicaController>,
    view: Option<ReplicaView>,
    pending: Option<ReplicaPending>,
    cleanup: HashSet<u64>,
    error: Option<String>,
    notice: Option<String>,
    left_behind: Option<(ReplicaChoice, PathBuf)>,
    shown: String,
}

impl ReplicaState {
    fn controller(&mut self, ctx: &eframe::egui::Context) -> &mut ReplicaController {
        self.controller
            .get_or_insert_with(|| ReplicaController::new(ctx.clone()))
    }
}

fn replica_wanted<'a>(
    choices: &'a [ReplicaChoice],
    origin: Option<&CommandOrigin>,
    offered: bool,
    role_lost: bool,
    awaiting: bool,
) -> Option<&'a ReplicaChoice> {
    if !offered || role_lost || awaiting {
        return None;
    }
    copy::find(choices, origin?)
}

fn replica_choices() -> Vec<ReplicaChoice> {
    media::prefs_get("replica_copies").unwrap_or_default()
}

fn save_replica_choices(choices: &[ReplicaChoice]) -> Result<(), String> {
    let owned: Vec<ReplicaChoice> = choices.to_vec();
    media::prefs_set("replica_copies", &owned)
}

fn replica_offered(bootstrap: &Bootstrap) -> bool {
    !bootstrap.host_paused && bootstrap.capabilities.iter().any(|c| c == copy::CAPABILITY)
}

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
    preparing: Option<std::sync::mpsc::Receiver<crate::takeover_copy::Outcome>>,
    offer_member: String,
    offer_roles: [bool; 2],
}

thread_local! {
    static HOSTS: RefCell<HashMap<String, Hosts>> = RefCell::new(HashMap::new());
    static REPLICA: RefCell<ReplicaState> = RefCell::new(ReplicaState::default());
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
            "Choose who can help with data copies or local voice gateways. Each member must accept their role and enable the work separately. The current server has not enabled planned moves."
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
    if !view.abilities.unexpected_takeover {
        offline.blocks.push(Block::Warning {
            title: "Automatic takeover is not confirmed".into(),
            text: "A saved copy alone cannot start a server. Both co-hosts need a running standby and a private voting connection. Check both standby processes before relying on automatic recovery.".into(),
        });
    } else {
        offline.blocks.push(Block::Note {
        text: format!(
            "An approved co-host with an up-to-date full copy continues the community after the host has been silent for {} seconds, but only when 2 of 3 approved copies agree. Nobody has to approve anything during the outage, and two hosts can never accept changes at the same time.",
            hosting::TAKEOVER_SILENCE_SECONDS
        ),
        });
    }
    if bootstrap.capabilities.iter().any(|v| v == "takeover-setup-v1")
        && view.candidates.iter().any(|c| c.candidate.user_id == view.you && c.candidate.holds(HostRole::Replica))
    {
        if state.preparing.is_some() {
            offline.blocks.push(Block::Status {text:"Preparing the standby. Automatic setup waits for both co-hosts and administrator approval…".into(),busy:true});
        } else {
            if bootstrap.standby_urls.len() == 2 {
                offline.actions.push(Action::new("auto_standby", "Start automatic takeover", Variant::Primary)
                    .enabled(!busy && url.starts_with("https://")).confirm(
                        "Run a standby on this PC?",
                        "Requires private voting in watch.json. Relay will store a full copy, wait up to 30 minutes for the other co-host and administrator, then run in the background even after Relay closes. If elected, this PC will host the community on local ports 4580 and 4581.",
                        "Start standby", None));
            }
            offline.actions.push(Action::new("prepare_standby","Prepare standby copy",Variant::Secondary)
                .enabled(!busy && url.starts_with("https://")).confirm(
                    "Keep a full standby copy?", "This computer will join the signed takeover agreement and store a private server copy. Start the standby service separately after both copies are verified.", "Prepare", None));
        }
    }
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
    if view.can_manage && ready_to_arm && bootstrap.capabilities.iter().any(|v| v == "takeover-setup-v1") {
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
            if mine.candidate.holds(HostRole::Replica) && replica_offered(bootstrap) {
                if let Some(copy_section) = replica_section(bootstrap, url, stale) {
                    sections.push(copy_section);
                }
            }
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

fn replica_section(bootstrap: &Bootstrap, url: &str, stale: bool) -> Option<Section> {
    let origin = super::origin_of(bootstrap, url);
    let choices = replica_choices();
    let choice = copy::find(&choices, &origin).cloned();
    let supported = copy::address_supported(&origin.url);
    REPLICA.with(|cell| {
        let state = cell.borrow();
        let active_view = state
            .view
            .clone()
            .filter(|v| Some(&v.choice) == choice.as_ref());
        let waiting = state.pending.is_some();
        let folder = choice.as_ref().and_then(|c| copy::copy_directory(c).ok());
        let left = state
            .left_behind
            .clone()
            .filter(|(old, _)| choice.is_none() && old.belongs_to(&origin));
        let mut sec = Section::new(
            "relay-hosts-copy",
            "Copy on this PC",
            Some("Save the messages and files your account can read on this PC while your Replica role is active."),
        );
        if let Some(notice) = &state.notice {
            sec.blocks.push(Block::Success { text: notice.clone() });
        }
        match &choice {
            None => {
                sec.blocks.push(Block::Text {
                    text: "Relay checks for changes every 30 seconds while you are signed in to this community. Switching communities pauses the copy.".into(),
                });
                sec.blocks.push(Block::Note {
                    text: "Stored in your Windows profile. End-to-end encrypted content stays encrypted; other content has no extra file encryption. Login secrets and private keys are not copied. Stop keeps files already saved. This copy cannot host the community.".into(),
                });
                if !supported {
                    sec.blocks.push(Block::Error {
                        text: ReplicaFault::Unsupported.explain().into(),
                    });
                }
                if waiting {
                    sec.blocks.push(Block::Status {
                        text: "Allowing this PC to copy…".into(),
                        busy: true,
                    });
                }
                sec.actions.push(
                    Action::new("replica_keep", "Keep a copy on this PC", Variant::Primary)
                        .enabled(supported && !waiting && !stale),
                );
                if let Some((_, path)) = &left {
                    sec.blocks.push(Block::Note {
                        text: "Copying has stopped. The copy already on this PC stays there until you delete this folder:".into(),
                    });
                    let display = path.display().to_string();
                    sec.blocks.push(Block::Code {
                        text: display.clone(),
                        copy: Some(display),
                    });
                }
            }
            Some(_) => {
                let retry;
                match &active_view {
                    Some(view) => {
                        let (tone, headline, lines) = copy::describe(view, Instant::now());
                        sec.blocks.push(match tone {
                            ReplicaTone::Good => Block::Success { text: headline },
                            ReplicaTone::Info => Block::Text { text: headline },
                            ReplicaTone::Warn => Block::Warning {
                                title: "Copy attention needed".into(),
                                text: headline,
                            },
                            ReplicaTone::Bad => Block::Error { text: headline },
                        });
                        for line in lines {
                            sec.blocks.push(Block::Note { text: line });
                        }
                        retry = matches!(
                            view.phase,
                            ReplicaPhase::Stopped(_)
                                | ReplicaPhase::Waiting {
                                    failed: Some(_),
                                    ..
                                }
                        );
                    }
                    None => {
                        if waiting {
                            sec.blocks.push(Block::Status {
                                text: "Allowing this PC to copy…".into(),
                                busy: true,
                            });
                        } else {
                            sec.blocks.push(Block::Text {
                                text: "Copying is paused. It continues when you are signed in to this community again with an active Replica role. Switching to another community pauses it.".into(),
                            });
                        }
                        retry = !waiting;
                    }
                }
                sec.blocks.push(Block::Note {
                    text: "This is a copy for safekeeping. It is not a claim that this PC could take over the community.".into(),
                });
                if retry {
                    sec.actions
                        .push(Action::new("replica_retry", "Retry", Variant::Primary).enabled(!waiting));
                }
                sec.actions
                    .push(Action::new("replica_stop", "Stop", Variant::Secondary).enabled(!waiting));
                if let Some(path) = &folder {
                    let display = path.display().to_string();
                    sec.blocks.push(Block::Note {
                        text: "End-to-end encrypted content stays encrypted; other content has no extra file encryption. Stop keeps the saved copy.".into(),
                    });
                    sec.blocks.push(Block::Code {
                        text: display.clone(),
                        copy: Some(display),
                    });
                }
            }
        }
        if let Some(error) = &state.error {
            sec.blocks.push(Block::Error { text: error.clone() });
        }
        Some(sec)
    })
}

fn replica_revoke_quietly(core: &mut Core, origin: CommandOrigin, replica_id: String) {
    let request_id = core.request_id();
    if core
        .send(Command::ReplicaToken {
            origin,
            action: ReplicaTokenAction::Revoke,
            replica_id,
            request_id,
        })
        .is_ok()
    {
        REPLICA.with(|cell| {
            cell.borrow_mut().cleanup.insert(request_id);
        });
    }
}

fn replica_start_mint(core: &mut Core, origin: CommandOrigin, choice: ReplicaChoice) {
    let request_id = core.request_id();
    let server_id = origin.server_id.clone();
    let result = core.on_server(
        &server_id,
        Command::ReplicaToken {
            origin,
            action: ReplicaTokenAction::Mint,
            replica_id: choice.replica_id.clone(),
            request_id,
        },
    );
    REPLICA.with(|cell| {
        let mut state = cell.borrow_mut();
        match result {
            Ok(()) => {
                state.error = None;
                state.notice = None;
                state.view = None;
                state.pending = Some(ReplicaPending::Mint { request_id, choice });
            }
            Err(refused) => {
                let message = refused
                    .body
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Relay is busy. Try again.")
                    .to_owned();
                state.error = Some(message);
            }
        }
    });
}

fn replica_stop(core: &mut Core, origin: CommandOrigin, choice: ReplicaChoice) {
    REPLICA.with(|cell| {
        let mut state = cell.borrow_mut();
        if let Some(controller) = state.controller.as_mut() {
            controller.stop();
        }
        state.view = None;
        if let Ok(folder) = copy::copy_directory(&choice) {
            state.left_behind = Some((choice.clone(), folder));
        }
    });
    let mut saved = replica_choices();
    copy::forget(&mut saved, &origin);
    let _ = save_replica_choices(&saved);
    let request_id = core.request_id();
    let server_id = origin.server_id.clone();
    let result = core.on_server(
        &server_id,
        Command::ReplicaToken {
            origin,
            action: ReplicaTokenAction::Revoke,
            replica_id: choice.replica_id,
            request_id,
        },
    );
    REPLICA.with(|cell| {
        let mut state = cell.borrow_mut();
        match result {
            Ok(()) => {
                state.error = None;
                state.pending = Some(ReplicaPending::Stop { request_id });
            }
            Err(refused) => {
                let message = refused
                    .body
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Relay is busy. Try again.");
                state.error = Some(format!(
                    "Copying stopped on this PC, but the access could not be removed yet: {message}"
                ));
            }
        }
    });
}

pub(super) fn tick(core: &mut Core) {
    let completed = HOSTS.with(|all| {
        let mut completed = Vec::new();
        for (key, state) in all.borrow_mut().iter_mut() {
            let Some(rx) = &state.preparing else {continue};
            let outcome = match rx.try_recv() {
                Ok(outcome) => outcome,
                Err(std::sync::mpsc::TryRecvError::Empty) => continue,
                Err(_) => crate::takeover_copy::Outcome::Stopped("The standby worker stopped. Refresh and retry.".into()),
            };
            state.preparing = None;
            if matches!(outcome, crate::takeover_copy::Outcome::Stopped(_)) {
                state.failure = Some(Failure {loading:false,message:outcome.text()});
            } else {
                state.notice = Some(outcome.text());
            }
            completed.push(key.clone());
        }
        completed
    });
    for key in completed { redraw(core,&key); }
    let now = Instant::now();
    let active_origin = core.active_server().and_then(|id| {
        let bootstrap = core.server(id)?;
        let url = core.server_url(id)?;
        Some((super::origin_of(bootstrap, url), replica_offered(bootstrap), scope(bootstrap)))
    });
    let role_lost = active_origin.as_ref().is_some_and(|(origin, _, key)| {
        HOSTS.with(|all| {
            all.borrow()
                .get(key)
                .and_then(|hosts| hosts.view.as_ref())
                .filter(|(owner, _)| owner == origin)
                .is_some_and(|(_, view)| {
                    !view.candidates.iter().any(|entry| {
                        entry.candidate.user_id == view.you
                            && entry.candidate.holds(HostRole::Replica)
                    })
                })
        })
    });
    let ctx = core.repaint_context().clone();
    let saved = replica_choices();
    let mut revoke: Vec<(CommandOrigin, String)> = Vec::new();
    let mut redraw_key: Option<String> = None;

    REPLICA.with(|cell| {
        let mut state = cell.borrow_mut();
        let events = state
            .controller
            .as_mut()
            .map(ReplicaController::poll)
            .unwrap_or_default();
        for event in events {
            let denied = matches!(
                &event,
                copy::Event::Finished {
                    result: Err(ReplicaFault::AccessDenied),
                    ..
                }
            );
            let Some(view) = state.view.as_mut() else {
                continue;
            };
            let accepted = view.apply(event, now);
            if accepted && denied {
                if let Some((origin, _, _)) = &active_origin {
                    if view.choice.belongs_to(origin) {
                        revoke.push((origin.clone(), view.choice.replica_id.clone()));
                    }
                }
            }
        }
        let awaiting = state.pending.is_some();
        let want = active_origin
            .as_ref()
            .and_then(|(origin, offered, _)| {
                replica_wanted(&saved, Some(origin), *offered, role_lost, awaiting)
            })
            .cloned();
        let running = state.view.as_ref().map(|v| &v.choice);
        if want.as_ref() != running {
            if let Some(controller) = state.controller.as_mut() {
                controller.stop();
            }
            state.view = None;
            if let Some(choice) = want {
                let next_view = match state.controller(&ctx).start(choice.clone()) {
                    Ok(generation) => ReplicaView::new(choice, generation),
                    Err(_) => {
                        let mut v = ReplicaView::new(choice, 0);
                        v.phase = ReplicaPhase::Stopped(ReplicaFault::Storage);
                        v
                    }
                };
                state.view = Some(next_view);
            }
        }
        let sig = format!(
            "{:?}|{:?}|{:?}|{:?}",
            state.view.as_ref().map(|v| (&v.choice.replica_id, &v.phase, v.last.is_some())),
            state.pending.is_some(),
            state.error,
            state.notice
        );
        if state.shown != sig {
            state.shown = sig;
            if let Some((_, _, key)) = &active_origin {
                redraw_key = Some(key.clone());
            }
        }
    });

    for (origin, replica_id) in revoke {
        replica_revoke_quietly(core, origin, replica_id);
    }
    if let Some(key) = redraw_key {
        redraw(core, &key);
    }
}

pub(super) fn before_logout(core: &mut Core, server_id: &str) {
    let origin = core.server(server_id).and_then(|b| {
        let url = core.server_url(server_id)?;
        Some(super::origin_of(b, url))
    });
    let mut to_revoke: Vec<ReplicaChoice> = Vec::new();
    REPLICA.with(|cell| {
        let mut state = cell.borrow_mut();
        if let Some(origin) = &origin {
            if state
                .view
                .as_ref()
                .is_some_and(|v| v.choice.belongs_to(origin))
            {
                if let Some(controller) = state.controller.as_mut() {
                    controller.stop();
                }
                if let Some(v) = state.view.take() {
                    to_revoke.push(v.choice);
                }
            }
            let minting = match state.pending.take() {
                Some(ReplicaPending::Mint { request_id, choice }) if choice.belongs_to(origin) => {
                    state.cleanup.insert(request_id);
                    Some(choice)
                }
                other => {
                    state.pending = other;
                    None
                }
            };
            if let Some(choice) = minting {
                to_revoke.push(choice);
            }
        }
    });
    if let Some(origin) = origin {
        for choice in to_revoke {
            replica_revoke_quietly(core, origin.clone(), choice.replica_id);
        }
    }
}

pub(super) fn shutdown() {
    REPLICA.with(|cell| {
        if let Some(controller) = cell.borrow_mut().controller.as_mut() {
            controller.shutdown();
        }
    });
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
        if matches!(action.as_str(), "replica_keep" | "replica_stop" | "replica_retry") {
            let origin = super::origin_of(bootstrap, url);
            let choices = replica_choices();
            let current = copy::find(&choices, &origin).cloned();
            match action.as_str() {
                "replica_keep" => {
                    if !replica_offered(bootstrap) {
                        return Err(ApiError::not_available("This server does not support copies."));
                    }
                    match ReplicaChoice::new(&origin) {
                        Ok(choice) => replica_start_mint(core, origin, choice),
                        Err(error) => REPLICA.with(|cell| cell.borrow_mut().error = Some(error)),
                    }
                }
                "replica_stop" => {
                    if let Some(choice) = current {
                        replica_stop(core, origin, choice);
                    }
                }
                "replica_retry" => {
                    if let Some(choice) = current {
                        let phase = REPLICA.with(|cell| {
                            cell.borrow()
                                .view
                                .as_ref()
                                .filter(|v| v.choice == choice)
                                .map(|v| v.phase.clone())
                        });
                        match phase {
                            Some(ReplicaPhase::Stopped(
                                ReplicaFault::AccessDenied | ReplicaFault::NoAccess | ReplicaFault::Vault,
                            ))
                            | None => replica_start_mint(core, origin, choice),
                            Some(ReplicaPhase::Stopped(_)) => {
                                REPLICA.with(|cell| cell.borrow_mut().view = None);
                            }
                            Some(_) => {
                                REPLICA.with(|cell| {
                                    if let Some(c) = cell.borrow_mut().controller.as_mut() {
                                        c.check_now();
                                    }
                                });
                            }
                        }
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        if state.failure.as_ref().is_some_and(|failure| failure.loading) {
            return Err(ApiError::field("action", "Refresh first: what is shown may be out of date."));
        }
        let Some((_, view)) = state.view.clone() else {
            return Err(ApiError::field("action", "The host settings are not loaded."));
        };
        if matches!(action.as_str(), "prepare_standby" | "auto_standby") {
            if state.preparing.is_some() || !view.candidates.iter().any(|c|
                c.candidate.user_id == view.you && c.candidate.holds(HostRole::Replica)) {
                return Err(ApiError::not_available("An approved co-host role is required."));
            }
            let (result,rx) = std::sync::mpsc::channel();
            let origin = super::origin_of(bootstrap,url);
            core.on_server(&bootstrap.server_id,Command::PrepareStandby {origin,result, automatic: action == "auto_standby"})
                .map_err(|_|ApiError::not_available("Connect to the host before preparing a standby."))?;
            state.preparing = Some(rx);
            state.failure = None;
            state.notice = None;
            return Ok(());
        }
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
    if let Update::ReplicaToken {
        origin,
        request_id,
        replica_id,
        outcome,
    } = update
    {
        let mut stray_revoke: Option<(CommandOrigin, String)> = None;
        let handled = REPLICA.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.cleanup.remove(request_id) {
                return true;
            }
            match (state.pending.take(), outcome) {
                (
                    Some(ReplicaPending::Mint {
                        request_id: id,
                        choice,
                    }),
                    ReplicaTokenOutcome::Minted { .. },
                ) if id == *request_id
                    && choice.replica_id == *replica_id
                    && choice.belongs_to(origin) =>
                {
                    let mut saved = replica_choices();
                    match copy::remember(&mut saved, choice.clone())
                        .and_then(|()| save_replica_choices(&saved))
                    {
                        Ok(()) => {
                            state.left_behind = None;
                            state.error = None;
                            state.notice = None;
                        }
                        Err(error) => {
                            state.error = Some(error);
                            stray_revoke = Some((origin.clone(), choice.replica_id));
                        }
                    }
                    true
                }
                (Some(ReplicaPending::Stop { request_id: id }), ReplicaTokenOutcome::Revoked { remote })
                    if id == *request_id =>
                {
                    if !remote {
                        state.notice = Some(
                            "Copying stopped on this PC. The community could not be reached, so its side of the access ends when it expires or you step down.".into(),
                        );
                    }
                    true
                }
                (other, outcome) => {
                    state.pending = other;
                    if matches!(outcome, ReplicaTokenOutcome::Minted { .. }) {
                        stray_revoke = Some((origin.clone(), replica_id.clone()));
                    }
                    false
                }
            }
        });
        if let Some((revoke_origin, revoke_id)) = stray_revoke {
            replica_revoke_quietly(core, revoke_origin, revoke_id);
        }
        if handled {
            let key = format!("{}|{}", origin.server_id, origin.user_id);
            redraw(core, &key);
        }
        return;
    }
    if let Update::RequestFailed { request_id, error } = update {
        let replica_owned = REPLICA.with(|cell| {
            let mut state = cell.borrow_mut();
            if state.cleanup.remove(request_id) {
                return true;
            }
            match state.pending.take() {
                Some(ReplicaPending::Mint { request_id: id, .. }) if id == *request_id => {
                    state.error = Some(format!("The copy was not started: {error}"));
                    true
                }
                Some(ReplicaPending::Stop { request_id: id }) if id == *request_id => {
                    state.error = Some(format!(
                        "Copying stopped on this PC, but its saved access could not be fully removed: {error}"
                    ));
                    true
                }
                other => {
                    state.pending = other;
                    false
                }
            }
        });
        if replica_owned {
            if let Some(server_id) = core.active_server().map(str::to_owned) {
                if let Some(bootstrap) = core.server(&server_id) {
                    let key = scope(bootstrap);
                    redraw(core, &key);
                }
            }
            return;
        }
    }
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

    #[test]
    fn replica_holder_sees_copy_section_and_never_classic_notice() {
        let approved = candidate("me", CandidateState::Approved, vec![HostRole::Replica], vec![HostRole::Replica]);
        let state = Hosts { view: Some((origin(), hosting_view(false, vec![approved]))), ..Default::default() };
        let mut bootstrap = Bootstrap::default();
        bootstrap.server_id = "6f6087b7-a4a8-4dba-b4c5-58bf76b59d6b".into();
        bootstrap.user.id = "me".into();
        bootstrap.capabilities.push(copy::CAPABILITY.into());
        let shown = view(&bootstrap, "https://one.example", &state, false);
        assert!(ids(&shown).contains(&"relay-hosts-copy".to_owned()));
        assert!(!serde_json::to_string(&shown).unwrap().to_lowercase().contains("classic"));
    }

    #[test]
    fn replica_wanted_only_matches_same_account_community_and_active_role() {
        let server = "6f6087b7-a4a8-4dba-b4c5-58bf76b59d6b";
        let choice = ReplicaChoice {
            source_url: "https://one.example".into(),
            server_id: server.into(),
            user_id: "alice".into(),
            replica_id: "f79a7de8-05d0-4297-b56d-7f34cc03a56d".into(),
        };
        let alice = CommandOrigin { url: "https://one.example".into(), server_id: server.into(), user_id: "alice".into() };
        let bob = CommandOrigin { url: "https://one.example".into(), server_id: server.into(), user_id: "bob".into() };
        assert_eq!(replica_wanted(&[choice.clone()], Some(&alice), true, false, false), Some(&choice));
        assert_eq!(replica_wanted(&[choice.clone()], Some(&bob), true, false, false), None);
        assert_eq!(replica_wanted(&[choice.clone()], Some(&alice), false, false, false), None);
        assert_eq!(replica_wanted(&[choice.clone()], Some(&alice), true, true, false), None);
        assert_eq!(replica_wanted(&[choice], Some(&alice), true, false, true), None);
    }
}
