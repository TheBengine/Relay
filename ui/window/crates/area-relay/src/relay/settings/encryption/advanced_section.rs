// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/encryption/EncryptionSections.tsx (AdvancedSection)

use crate::relay::components::relay_controls::{said, Note};
use crate::relay::modals::{Typed, TypedConfirmModal};
use crate::relay::state::e2ee_types::group_code;
use crate::relay::state::relay_encryption::relay_encryption;
use css::RelaySettings as styles;
use host::relay;
use serde_json::{json, Value};
use ui::commands::modal_commands;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use view::prelude::*;

fn revoke(device: &Str) {
    let device = device.clone();
    modal_commands::push(modal_commands::modal(move || {
        let run = Typed::new(with!((device) move |typed: Str| {
            let params = json!({"device_id": device, "typed": typed});
            async move { relay::invoke::<Value>("e2ee.devices.revoke", &params).await.map(drop) }
        }));
        jsx! {
            <TypedConfirmModal title="Revoke your other device?"
                body="This removes this device's server registration. Conversations must rotate their keys before that device can receive new protected content."
                expected={device.clone()} prompt={Str::from(format!("Type this exact device ID to confirm: {device}"))}
                confirmLabel="Revoke Device" run={run} />
        }
    }));
}

fn reset(own: &Str) {
    let own = own.clone();
    modal_commands::push(modal_commands::modal(move || {
        let run = Typed::new(with!((own) move |typed: Str| {
            let params = json!({"device_id": own, "typed": typed});
            async move { relay::invoke::<Value>("e2ee.device.reset", &params).await.map(drop) }
        }));
        jsx! {
            <TypedConfirmModal title="Reset this device?"
                body="This creates a new device and fingerprint. People must verify the new fingerprint before protected conversations and calls can resume. Previous encrypted history may become unreadable on this new device. The server cannot recover its keys."
                expected={Str::Static("RESET DEVICE")} prompt={Str::Static("Type RESET DEVICE to confirm.")} confirmLabel="Reset Device" run={run} />
        }
    }));
}

/// One's devices, everyone's device identities, and starting over.
#[component]
pub fn AdvancedSection() -> Node {
    let e2ee = relay_encryption();
    let devices = e2ee.devices();
    let Some(status) = e2ee.status() else { return Node::default() };
    let Some(own) = status.own.as_ref().map(|own| own.device_id.clone()) else { return Node::default() };
    let history = status.history.map(|history| {
        let mebibytes = |bytes: f64| format!("{:.1} MiB", bytes / 1_048_576.0);
        let (used, limit) = (mebibytes(history.archived_bytes), mebibytes(history.byte_limit));
        let (records, segments, most) = (history.records, history.segments, history.segment_limit);
        jsx! { <Note>{format!("Protected archive: {used} of {limit} · {records} records · {segments} of {most} archive segments")}</Note> }
    });
    let registered = devices.iter().flat_map(|devices| &devices.own).map(|device| {
        let id = device.device_id.clone();
        jsx! {
            <div key={id.clone()} className={styles::listRow}>
                <div className={styles::listRowMain}>
                    <span className={styles::listRowTitle}>{device.label.clone()}</span>
                    <span className={styles::listRowMeta}>{format!("Device ID: {id}")}</span>
                    <span className={styles::mono}>{group_code(device.security_code.as_ref())}</span>
                </div>
                {(!device.current).then(|| jsx! {
                    <Button small variant={ButtonVariant::Danger} onClick={move || revoke(&id)}>{said("Revoke this device")}</Button>
                })}
            </div>
        }
    });
    let identities = devices.iter().flat_map(|devices| &devices.identities).map(|of| {
        let (user, device) = (&of.user_id, &of.device_id);
        jsx! {
            <div key={format!("{user}:{device}")} className={styles::listRowMain}>
                <span className={styles::listRowMeta}>
                    {format!("{} · Device {} · Account ID: {user} · Device ID: {device}", of.name, of.index)}
                </span>
                <span className={styles::mono}>{group_code(of.security_code.as_ref())}</span>
            </div>
        }
    });
    jsx! {
        <SettingsSection id="relay-e2ee-devices" title={said("Advanced")} isAdvanced defaultExpanded={false}>
            <div className={styles::stack}>
                {status.problem.clone().map(|problem| jsx! { <p className={styles::fieldError}>{problem}</p> })}
                {status.detail.clone().map(|detail| jsx! { <Note>{detail}</Note> })}
                <Note>{said(format!("Current device ID: {own}"))}</Note>
                {history}
                <div className={styles::cardTitle}>{said("Your registered devices")}</div>
                <Note>{said("Revoke a device you no longer use. This does not approve other people's devices.")}</Note>
                <div className={styles::list}>{registered.collect::<Vec<_>>()}</div>
                <details>
                    <summary className={styles::listRowMeta}>{said("People's device identities")}</summary>
                    <div className={styles::list}>{identities.collect::<Vec<_>>()}</div>
                </details>
                <Note>{said("Resetting creates a new device identity. It does not recover old encrypted messages; keep your existing device keys.")}</Note>
                <div className={styles::row}>
                    <Button small variant={ButtonVariant::Danger} onClick={move || reset(&own)} data-flx="relay.e2ee.reset">
                        {said("Reset this encryption device")}
                    </Button>
                </div>
                <Note>{said("New people and devices are trusted the first time they are seen. A new device or code of someone you verified is only trusted after you accept it. There is no server-side recovery for encryption keys. The server can still see account, channel, membership, timing and traffic metadata.")}</Note>
            </div>
        </SettingsSection>
    }
}
