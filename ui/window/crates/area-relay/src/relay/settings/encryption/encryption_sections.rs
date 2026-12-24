// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/encryption/EncryptionSections.tsx

//! The parts of the Encryption page; what stands under "Advanced" is in `advanced_section.rs`. The core words the state.

use crate::relay::components::relay_controls::{said, FieldError, Note};
use crate::relay::screens::open_verify_device;
use crate::relay::state::e2ee_types::{group_code, E2eeDevice, Level, Standing, SummaryKind};
use crate::relay::state::flow_types::Tone;
use crate::relay::state::relay_encryption::relay_encryption;
use css::RelaySettings as styles;
use serde_json::{json, Value};
use ui::commands::text_copy_commands;
use ui::components::form::Input;
use ui::dialogs::shared::SettingsSection;
use ui::warning_alert::WarningAlert;
use ui::{Button, ButtonVariant};
use view::prelude::*;
use view::IntoNode;

const NEARLY_FULL: f64 = 0.8;

fn tone_class(tone: Tone) -> &'static str {
    match tone {
        Tone::Good => styles::badgeGood,
        Tone::Bad => styles::fieldError,
        Tone::Muted => styles::listRowMeta,
    }
}

/// The card at the top, and the notices under it.
#[component]
pub fn SummarySection(on_show_own_code: Callback) -> Node {
    let e2ee = relay_encryption();
    let Some(status) = e2ee.status() else { return Node::default() };
    let Some(summary) = status.summary.clone() else { return Node::default() };
    let notices = status.notices.iter().map(|notice| {
        let device = notice.device_id.clone();
        jsx! {
            <div key={device.clone()} className={styles::card} data-flx="relay.e2ee.notice">
                <div className={styles::cardTitle}>{notice.title.clone()}</div>
                <Note>{notice.body.clone()}</Note>
                <div className={styles::row}>
                    <Button small variant={ButtonVariant::Secondary} onClick={move || e2ee.tell("e2ee.notice.dismiss", json!({"device_id": device}))}>
                        {said("OK")}
                    </Button>
                </div>
            </div>
        }
    });
    jsx! {
        <div className={styles::stack} data-flx="relay.e2ee.summary">
            <div className={styles::card}>
                <div className={tone_class(summary.tone)}>{summary.title}</div>
                <Note>{summary.description}</Note>
                {status.problem.clone().map(|problem| jsx! { <p className={styles::fieldError}>{problem}</p> })}
                <div className={styles::row}>
                    {(summary.kind == SummaryKind::NeedsReview).then(|| jsx! {
                        <Button small onClick={move || e2ee.review_changes()} data-flx="relay.e2ee.review">{said("Review changes")}</Button>
                    })}
                    <Button small variant={ButtonVariant::Secondary} onClick={move || e2ee.tell("e2ee.retry", Value::Null)} data-flx="relay.e2ee.refresh">
                        {said("Refresh devices")}
                    </Button>
                    {summary.can_show_own_code.then(|| jsx! {
                        <Button small variant={ButtonVariant::Secondary} onClick={on_show_own_code} data-flx="relay.e2ee.show-own-code">
                            {said("Show my security code")}
                        </Button>
                    })}
                </div>
            </div>
            {notices.collect::<Vec<_>>()}
            {status.history.filter(|history| history.fullness() >= NEARLY_FULL).map(|_| jsx! {
                <WarningAlert title={said("History archive nearly full")}>
                    {said("Your protected history archive is nearly full. Make a history backup before moving to a new device. Relay preserves existing messages and keys when the limit is reached.")}
                </WarningAlert>
            })}
        </div>
    }
}

/// The community's message protection, the owner's switch, and this person's own consent.
#[component]
pub fn ProtectionSection() -> Node {
    let e2ee = relay_encryption();
    let confirm_off = use_state(|| false);
    let Some(protection) = e2ee.protection() else { return Node::default() };
    let revision = protection.revision;
    let set_level = move |level: &'static str| move || view::spawn(async move {
        e2ee.call("protection.set", json!({"level": level, "revision": revision})).await;
        confirm_off.set(false);
    });
    let accept = move |accepted: bool| move || e2ee.tell("e2ee.open_mode.accept", json!({"accepted": accepted, "revision": revision}));
    let open = protection.level == Level::Open;
    let own_choice = match protection.standing {
        Standing::Accepted if open => jsx! {
            <>
                <Note>{said("You accepted this server without end-to-end encryption.")}</Note>
                <div className={styles::row}>
                    <Button small variant={ButtonVariant::Secondary} onClick={accept(false)} data-flx="relay.e2ee.keep-encrypted">
                        {said("Keep my messages encrypted")}
                    </Button>
                </div>
                <Note>{said("This keeps your new messages encrypted and ends any current call here. To join again, you must accept the server's choice.")}</Note>
            </>
        },
        Standing::NeedsDecision if open => jsx! {
            <>
                <Note>{said("Your messages stay encrypted until you agree.")}</Note>
                <div className={styles::row}>
                    <Button small variant={ButtonVariant::Secondary} onClick={accept(true)} data-flx="relay.e2ee.accept-open">
                        {said("Accept and continue")}
                    </Button>
                </div>
            </>
        },
        _ => Node::default(),
    };
    let owner_choice = match (protection.owner, open, confirm_off.get()) {
        (false, ..) => Node::default(),
        (_, false, false) => jsx! {
            <div className={styles::row}>
                <Button small variant={ButtonVariant::Danger} onClick={move || confirm_off.set(true)} data-flx="relay.e2ee.ask-off">
                    {said("Turn off end-to-end encryption…")}
                </Button>
            </div>
        },
        (_, false, true) => jsx! {
            <WarningAlert title={said("Turn off end-to-end encryption?")}>
                <div className={styles::stack}>
                    <span>{said("This is for the whole community. Nobody is switched automatically. Each person is asked, and until they agree their messages stay encrypted.")}</span>
                    <span>{said("Messages, files and calls in this mode can be read by whoever runs the server. Earlier encrypted history stays encrypted. You can turn encryption back on at any time.")}</span>
                    <div className={styles::row}>
                        <Button small variant={ButtonVariant::Danger} onClick={set_level("open")} data-flx="relay.e2ee.switch-off">
                            {said("Turn off for this community")}
                        </Button>
                        <Button small variant={ButtonVariant::Secondary} onClick={move || confirm_off.set(false)}>{said("Cancel")}</Button>
                    </div>
                </div>
            </WarningAlert>
        },
        (_, true, _) => jsx! {
            <div className={styles::row}>
                <Button small variant={ButtonVariant::Secondary} onClick={set_level("protected")} data-flx="relay.e2ee.switch-on">
                    {said("Turn end-to-end encryption back on")}
                </Button>
            </div>
        },
    };
    jsx! {
        <SettingsSection id="relay-e2ee-protection" title={said("Message protection")}
            description={said("Whether messages, files and calls in this community use end-to-end encryption.")}>
            <div className={styles::stack}>
                <div className={if open { styles::fieldError } else { styles::badgeGood }}>{protection.title.clone()}</div>
                <Note>{protection.description.clone()}</Note>
                {own_choice}
                {owner_choice}
                <FieldError error={e2ee.error()} field="revision" />
            </div>
        </SettingsSection>
    }
}

#[component]
fn DeviceRow(user: Str, device: E2eeDevice) -> Node {
    let e2ee = relay_encryption();
    let pasted = use_state(Str::default);
    let busy = e2ee.is_pending(&user, &device.device_id);
    let ids = (user.clone(), device.device_id.clone());
    let code = device.security_code.clone().unwrap_or_default();
    let compare = with!((ids) move || open_verify_device(ids.0.parse().unwrap_or_default(), ids.1.clone()));
    let accept = with!((ids, code) move || {
        let (ids, code) = (ids.clone(), code.clone());
        view::spawn(async move { let _ = e2ee.device_action("e2ee.trust.accept", ids, &[("fingerprint", &code)]).await; });
    });
    let forget = with!((ids) move || {
        let ids = ids.clone();
        view::spawn(async move { let _ = e2ee.device_action("e2ee.verify.remove", ids, &[]).await; });
    });
    let verify = move || {
        let (ids, code, typed) = (ids.clone(), code.clone(), pasted.get());
        view::spawn(async move {
            if e2ee.device_action("e2ee.verify.confirm", ids, &[("fingerprint", &code), ("pasted", &typed)]).await {
                pasted.set(Str::default());
            }
        });
    };
    jsx! {
        <div className={styles::stack} data-flx="relay.e2ee.device">
            <div className={styles::listRowTitle}>{said(format!("Device {}", device.index))}</div>
            <div className={tone_class(device.tone)}>{device.label}</div>
            {device.note.map(|note| jsx! { <Note>{note}</Note> })}
            <div className={styles::mono}>{group_code(device.security_code.as_ref())}</div>
            <div className={styles::row}>
                {device.needs_review.then(|| jsx! {
                    <Button small disabled={busy} onClick={accept} data-flx="relay.e2ee.accept-code">{said("Accept new code")}</Button>
                })}
                <Button small variant={ButtonVariant::Secondary} disabled={busy} onClick={compare} data-flx="relay.e2ee.compare">
                    {said("Compare security code")}
                </Button>
                {device.verified.then(|| jsx! {
                    <Button small variant={ButtonVariant::Secondary} disabled={busy} onClick={forget} data-flx="relay.e2ee.unverify">
                        {said("Remove verified mark")}
                    </Button>
                })}
            </div>
            {(!device.verified).then(|| jsx! {
                <details data-flx="relay.e2ee.paste">
                    <summary className={styles::listRowMeta}>{said("Advanced · paste a code or card")}</summary>
                    <div className={styles::stack}>
                        <Note>{said("Or paste the full code or card they sent you. Do not copy the code from this device list.")}</Note>
                        <Input value={pasted.get()} maxLength={4096} placeholder="Paste their security code or verification card here"
                            onChange={move |event: AnyEvent| pasted.set(event.value().into())} />
                        <div className={styles::row}>
                            <Button small disabled={busy || pasted.get().trim().is_empty()} onClick={verify}>{said("Verify device")}</Button>
                        </div>
                    </div>
                </details>
            })}
            {busy.then(|| jsx! { <Note>{said("Updating verification…")}</Note> })}
        </div>
    }
}

/// People and their devices.
#[component]
pub fn PeopleSection() -> Node {
    let e2ee = relay_encryption();
    let people = e2ee.people();
    let rows = people.iter().map(|person| {
        let user = person.user_id.clone();
        let count = match person.devices.len() {
            1 => "1 registered device".to_string(),
            count => format!("{count} registered devices"),
        };
        let shown = if e2ee.is_expanded(&user) { person.devices.as_slice() } else { &[] };
        let devices = shown.iter().map(|device| jsx! { <DeviceRow key={device.device_id.clone()} user={user.clone()} device={device.clone()} /> });
        jsx! {
            <div key={user.clone()} className={styles::card} data-flx="relay.e2ee.person">
                <div className={styles::cardHeader}>
                    <div className={styles::listRowMain}>
                        <span className={styles::listRowTitle}>{person.name.clone()}</span>
                        <span className={tone_class(person.tone)}>{person.label.clone()}</span>
                        <span className={styles::listRowMeta}>{said(count)}</span>
                    </div>
                    <Button small variant={ButtonVariant::Secondary} onClick={with!((user) move || e2ee.toggle(&user))}>{person.action.clone()}</Button>
                </div>
                {devices.collect::<Vec<_>>()}
            </div>
        }
    });
    jsx! {
        <SettingsSection id="relay-e2ee-people" title={said("People and devices")}
            description={said("Optional: compare security codes with a person to mark them Verified. After that, Relay asks you before trusting a new device or code of theirs.")}>
            <div className={styles::list}>
                {people.is_empty().then(|| jsx! { <Note>{said("No other devices are registered in this community yet.")}</Note> })}
                {rows.collect::<Vec<_>>()}
                <FieldError error={e2ee.error()} field="pasted" />
            </div>
        </SettingsSection>
    }
}

/// A button that copies `text`.
pub fn copy_button(label: &'static str, text: Option<Str>) -> Node {
    let disabled = text.as_ref().is_none_or(|text| text.is_empty());
    let copy = move || {
        if let Some(text) = text.clone() {
            view::spawn(async move { let _ = text_copy_commands::copy(&text, false).await; });
        }
    };
    jsx! { <Button small variant={ButtonVariant::Secondary} disabled={disabled} onClick={copy}>{said(label)}</Button> }.into_node()
}

/// One's own security code and verification card.
#[component]
pub fn OwnCodeSection(open: bool) -> Node {
    let Some(own) = relay_encryption().status().and_then(|status| status.own.clone()) else { return Node::default() };
    jsx! {
        <SettingsSection id="relay-e2ee-own-code" title={said("Your security code")} isAdvanced defaultExpanded={open}
            description={said("Optional. Compare this code with someone on a call or in person, or send it through a contact method you already trust, so they can mark you Verified. It contains public information only.")}>
            <div className={styles::stack}>
                <div className={styles::mono}>{group_code(own.security_code.as_ref())}</div>
                <div className={styles::row}>
                    {copy_button("Copy my security code", own.security_code)}
                    {copy_button("Copy verification card", own.card)}
                </div>
                <Note>{said("A new device of yours joins each conversation automatically once the device that manages its keys is online.")}</Note>
            </div>
        </SettingsSection>
    }
}
