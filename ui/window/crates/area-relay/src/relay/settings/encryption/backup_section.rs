// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/encryption/BackupSection.tsx

//! "Backup and recovery": history to a new PC with a code used once, and backups with their own passphrase.
//! What is typed here is sent to the core once and forgotten at once.

use super::encryption_sections::copy_button;
use crate::relay::components::relay_controls::{said, FieldError, Note};
use crate::relay::modals::BackupViewerModal;
use crate::relay::state::e2ee_types::Outcome;
use crate::relay::state::relay_encryption::relay_encryption;
use css::RelaySettings as styles;
use serde_json::{json, Value};
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// The core checks it again.
const SHORTEST_PASSPHRASE: usize = 12;

fn outcome(result: Option<&Outcome>) -> Node {
    let Some(result) = result else { return Node::default() };
    jsx! { <p className={if result.ok { styles::badgeGood } else { styles::fieldError }}>{result.message.clone()}</p> }
}

#[component]
fn TransferPart() -> Node {
    let e2ee = relay_encryption();
    let entered = use_state(Str::default);
    let Some(transfer) = e2ee.transfer() else { return Node::default() };
    let busy = transfer.pending;
    let approve = move || {
        let code = entered.get();
        entered.set(Str::default());
        e2ee.tell("e2ee.transfer.approve", json!({"code": code}));
    };
    let code = transfer.code.clone().filter(|code| !code.is_empty());
    let can_cancel = code.is_some() || busy;
    let step = if !transfer.available {
        jsx! { <Note>{transfer.unavailable_reason.clone().unwrap_or_default()}</Note> }
    } else if let Some(code) = code {
        jsx! {
            <>
                <span>{said("On the original PC, open Encryption → Backup and recovery and enter this code:")}</span>
                <div className={styles::mono}>{code.clone()}</div>
                <div className={styles::row}>
                    {copy_button("Copy transfer code", Some(code))}
                    <Button small disabled={busy} onClick={move || e2ee.tell("e2ee.transfer.receive", Value::Null)}>{said("Receive history")}</Button>
                </div>
                <Note>{said("Choose Receive history after approving the code on your original PC. Keep this window open until the transfer finishes.")}</Note>
            </>
        }
    } else {
        jsx! {
            <>
                <div className={styles::row}>
                    <Button small variant={ButtonVariant::Secondary} disabled={busy} onClick={move || e2ee.tell("e2ee.transfer.start", Value::Null)}>
                        {said("This is my new PC")}
                    </Button>
                </div>
                <Input type="password" label="On the original PC: paste the code from your new PC" placeholder="Transfer code from your new PC"
                    value={entered.get()} maxLength={128} disabled={busy} onChange={move |event: AnyEvent| entered.set(event.value().into())} />
                <div className={styles::row}>
                    <Button small disabled={busy || entered.get().trim().is_empty()} onClick={approve}>{said("Approve and send history")}</Button>
                </div>
            </>
        }
    };
    jsx! {
        <div className={styles::stack} data-flx="relay.e2ee.transfer">
            <div className={styles::cardTitle}>{said("Move history to another PC")}</div>
            <Note>{said("Approve on a PC that can already read your messages. Both PCs must be signed in to the same account and community. A temporary encrypted copy travels through the server. The transfer code stays on your PCs. The server stops serving it after 15 minutes, or on restart. This is not an online backup.")}</Note>
            {step}
            {busy.then(|| jsx! {
                <Note>{if transfer.sending { "Encrypting and sending history…" } else { "Receiving and checking history…" }}</Note>
            })}
            {can_cancel.then(|| jsx! {
                <div className={styles::row}>
                    <Button small variant={ButtonVariant::Secondary} onClick={move || e2ee.tell("e2ee.transfer.cancel", Value::Null)}>
                        {said("Cancel transfer")}
                    </Button>
                </div>
            })}
            {outcome(transfer.result.as_ref())}
            <FieldError error={e2ee.error()} field="code" />
        </div>
    }
}

#[component]
fn BackupPart() -> Node {
    let e2ee = relay_encryption();
    let password = use_state(Str::default);
    let repeat = use_state(Str::default);
    let status = e2ee.status();
    let backup = e2ee.backup();
    let connected = status.as_ref().is_some_and(|status| status.connected);
    let can_create = connected && status.and_then(|status| status.own.clone()).is_some_and(|own| !own.device_id.is_empty());
    let busy = backup.pending;
    let valid = password.get().chars().count() >= SHORTEST_PASSPHRASE;
    let send = move |method: &'static str| move || {
        let passphrase = password.get();
        password.set(Str::default());
        repeat.set(Str::default());
        e2ee.tell(method, json!({"passphrase": passphrase}));
    };
    jsx! {
        <div className={styles::stack} data-flx="relay.e2ee.backup">
            <div className={styles::cardTitle}>{said("History backup")}</div>
            <Note>{said("Keep a private copy of messages this PC has already opened. Its separate passphrase lets you read the backup on another PC, even while signed out. A backup shows saved messages. It does not confirm a new device or let it send messages. Attached files must still be available separately.")}</Note>
            {(!connected).then(|| jsx! { <Note>{said("You can open an existing backup here. Connect to a community to create a new one.")}</Note> })}
            <Input type="password" label="Backup passphrase" placeholder="At least 12 characters · use a long, unique passphrase"
                value={password.get()} maxLength={1024} disabled={busy} onChange={move |event: AnyEvent| password.set(event.value().into())} />
            {can_create.then(|| jsx! {
                <Input type="password" label="Repeat passphrase to create a backup" placeholder="Type the same passphrase again"
                    value={repeat.get()} maxLength={1024} disabled={busy} onChange={move |event: AnyEvent| repeat.set(event.value().into())} />
            })}
            <div className={styles::row}>
                <Button small disabled={busy || !can_create || !valid || password.get() != repeat.get()} onClick={send("e2ee.backup.create")}>
                    {said("Create history backup")}
                </Button>
                <Button small variant={ButtonVariant::Secondary} disabled={busy || !valid} onClick={send("e2ee.backup.open")}>
                    {said("Open history backup")}
                </Button>
            </div>
            {busy.then(|| jsx! { <Note>{said("Protecting or opening history…")}</Note> })}
            {outcome(backup.result.as_ref())}
            {backup.opened.clone().map(|opened| {
                let show = move || {
                    let opened = opened.clone();
                    modal_commands::push(modal_commands::modal(move || jsx! { <BackupViewerModal opened={opened.clone()} /> }));
                };
                jsx! {
                    <div className={styles::row}>
                        <Button small variant={ButtonVariant::Secondary} onClick={show}>{said("Show saved history")}</Button>
                    </div>
                }
            })}
            <FieldError error={e2ee.error()} field="passphrase" />
        </div>
    }
}

#[component]
pub fn BackupSection(default_expanded: bool) -> Node {
    jsx! {
        <SettingsSection id="relay-e2ee-backup" title={said("Backup and recovery")} isAdvanced defaultExpanded={default_expanded}
            description={said("Using a new PC? Request message history from your original PC, or read a saved backup.")}>
            <div className={styles::stack}>
                <TransferPart />
                <BackupPart />
            </div>
        </SettingsSection>
    }
}
