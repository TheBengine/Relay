// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/modals/VerifySecurityCodeModal.tsx

use crate::relay::components::relay_controls::{FieldError, Note};
use base::{tr, Id};
use css::RelaySettings as styles;
use host::relay::{self, RelayError};
use serde::Deserialize;
use serde_json::{json, Value};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct VerifyDevice {
    index: u32,
    device_id: Str,
    fingerprint: Str,
    /// `None` when no safety number can be made.
    rows: Option<Vec<Str>>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct VerifyCode {
    name: Str,
    devices: Vec<VerifyDevice>,
}

/// "Verify <name>": compare security codes with one person. Nothing is approved unless "They match" is chosen.
/// The codes are public, never key material.
#[component]
pub fn VerifySecurityCodeModal(user_id: Id, device_id: Option<Str>, guild_id: Option<Id>) -> Node {
    let code = use_state(|| None::<Rc<VerifyCode>>);
    let mismatch = use_state(|| false);
    let error = use_state(|| None::<RelayError>);
    let busy = use_state(|| false);
    let index = use_state(|| 0usize);
    use_effect((user_id, device_id.clone(), guild_id), move || {
        let live = Rc::new(std::cell::Cell::new(true));
        view::spawn(with!((live) async move {
            let params = json!({"user_id": user_id, "device_id": device_id, "guild_id": guild_id});
            let answer = relay::invoke::<VerifyCode>("e2ee.verify.get", &params).await;
            match answer {
                _ if !live.get() => {}
                Ok(answer) => batch(|| {
                    code.set(Some(Rc::new(answer)));
                    mismatch.set(false);
                }),
                Err(refused) => error.set(Some(refused)),
            }
        }));
        move || live.set(false)
    });

    let code = code.get();
    let devices = code.as_ref().map_or(&[][..], |code| &code.devices);
    let device = devices.get(index.get().min(devices.len().saturating_sub(1)));
    let is_last = index.get() + 1 >= devices.len();
    let confirm = device.map(|device| {
        let params = json!({"user_id": user_id, "guild_id": guild_id, "device_id": device.device_id, "fingerprint": device.fingerprint});
        move || {
            busy.set(true);
            view::spawn(with!((params) async move {
                match relay::invoke::<Value>("e2ee.verify.confirm", &params).await {
                    Ok(_) if is_last => modal_commands::pop(),
                    Ok(_) => index.update(|index| *index += 1),
                    Err(refused) => error.set(Some(refused)),
                }
                busy.set(false);
            }));
        }
    });
    let has_rows = device.is_some_and(|device| device.rows.is_some());
    let title = match &code {
        Some(code) => tr!("Verify {name}", name = &code.name),
        None => tr!("Verify"),
    };
    let device_buttons = || devices.iter().enumerate().map(|(i, device)| {
        let variant = if i == index.get() { ButtonVariant::Primary } else { ButtonVariant::Secondary };
        let choose = move || {
            index.set(i);
            mismatch.set(false);
        };
        jsx! {
            <Button key={device.device_id.clone()} small variant={variant} onClick={choose}><Trans>{tr!("Device {n}", n = device.index)}</Trans></Button>
        }
    }).collect::<Vec<_>>();
    let rows = match device.and_then(|device| device.rows.as_ref()) {
        Some(rows) => {
            let rows = rows.iter().map(|row| jsx! { <div key={row.clone()} className={styles::mono}>{row.clone()}</div> });
            jsx! { <div className={styles::card} data-flx="relay.verify.code">{rows.collect::<Vec<_>>()}</div> }
        }
        None => jsx! {
            <p className={styles::fieldError}><Trans>"The safety number is unavailable for this device. Use its security code instead."</Trans></p>
        },
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="relay.verify.root">
            <modal::Header title={jsx! { <Trans>{title}</Trans> }} data-flx="relay.verify.header" />
            <modal::Content data-flx="relay.verify.content">
                <modal::ContentLayout>
                    {code.as_ref().map(|code| jsx! {
                        <div className={styles::stack}>
                            <modal::Description>
                                <Trans>{tr!("Read these numbers to {name} on a call or in person. If they match, choose They match.", name = &code.name)}</Trans>
                            </modal::Description>
                            {(devices.len() > 1).then(|| jsx! { <div className={styles::row} data-flx="relay.verify.devices">{device_buttons()}</div> })}
                            {rows}
                            <Note><Trans>"You both see the same numbers. Compare them on a call or in person, not in a message sent through this app or the server."</Trans></Note>
                            {mismatch.get().then(|| jsx! {
                                <div className={styles::fieldError} role="alert" data-flx="relay.verify.mismatch">
                                    <Trans>"Do not approve this device. If it is already approved, close this dialog and remove its verification. The numbers should be identical. Ask the person to open Encryption on their PC and check that it is the right device, then compare again. If they still differ, someone may be impersonating one of you."</Trans>
                                </div>
                            })}
                        </div>
                    })}
                    <FieldError error={error.get()} />
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="relay.verify.footer">
                {match confirm.filter(|_| has_rows && !mismatch.get()) {
                    Some(confirm) => jsx! {
                        <>
                            <Button variant={ButtonVariant::Secondary} onClick={move || mismatch.set(true)} data-flx="relay.verify.differ">
                                <Trans>"They don't match"</Trans>
                            </Button>
                            <Button onClick={confirm} submitting={busy.get()} data-flx="relay.verify.match"><Trans>"They match"</Trans></Button>
                        </>
                    },
                    None => jsx! {
                        <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop} data-flx="relay.verify.close"><Trans>"Close"</Trans></Button>
                    },
                }}
            </modal::Footer>
        </modal::Root>
    }
}
