// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/RelayEncryption.ts

//! What the Encryption page shows. All encryption runs in the core; this mirrors its state and sends the
//! person's decisions. The core tells topic `e2ee` when anything changes, and everything is asked for again.

use super::e2ee_types::{BackupEvent, E2eeOwnDevices, E2eePerson, E2eeStatus, ProtectionState, TransferState};
use ui_base::utils::futures::both;
use host::relay::{self, RelayError};
use host::Subscription;
use rx::{Obs, ObsSet};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use view::Str;

const ACTION_WAIT_MS: f64 = 10_000.0;

pub struct RelayEncryption {
    status: Obs<Option<Rc<E2eeStatus>>>,
    people: Obs<Rc<Vec<E2eePerson>>>,
    devices: Obs<Option<Rc<E2eeOwnDevices>>>,
    protection: Obs<Option<Rc<ProtectionState>>>,
    backup: Obs<Rc<BackupEvent>>,
    transfer: Obs<Option<Rc<TransferState>>>,
    /// The people whose devices are shown.
    expanded: ObsSet<Str>,
    /// Devices with an action under way, by person and device.
    pending: ObsSet<(Str, Str)>,
    error: Obs<Option<RelayError>>,
    told: RefCell<Vec<Subscription>>,
}

rx::store! {
    pub fn relay_encryption() -> RelayEncryption = RelayEncryption {
        status: Obs::new(None),
        people: Obs::new(Rc::default()),
        devices: Obs::new(None),
        protection: Obs::new(None),
        backup: Obs::new(Rc::default()),
        transfer: Obs::new(None),
        expanded: ObsSet::new(),
        pending: ObsSet::new(),
        error: Obs::new(None),
        told: RefCell::new(Vec::new()),
    };
}

#[derive(Default, Deserialize)]
struct People {
    people: Vec<E2eePerson>,
}

impl RelayEncryption {
    /// When the page opens. Safe to call again.
    pub fn open(&'static self) {
        if self.told.borrow().is_empty() {
            self.told.replace(vec![
                relay::on_topic("e2ee", |_| self.reload()),
                relay::on_topic("e2ee.backup", |value| {
                    if let Ok(event) = BackupEvent::deserialize(value) {
                        self.backup.set(Rc::new(event));
                    }
                }),
                relay::on_topic("e2ee.transfer", |value| {
                    if let Ok(state) = TransferState::deserialize(value) {
                        self.transfer.set(Some(Rc::new(state)));
                    }
                }),
            ]);
        }
        self.reload();
    }

    pub fn close(&self) {
        self.told.take();
    }

    fn reload(&'static self) {
        view::spawn(async {
            if let Err(refused) = self.ask().await {
                self.error.set(Some(refused));
            }
        });
    }

    async fn ask(&self) -> Result<(), RelayError> {
        let status = relay::invoke::<Rc<E2eeStatus>>("e2ee.status", &()).await?;
        let transfer = relay::invoke("e2ee.transfer.get", &());
        let (people, devices, protection, transfer) = if status.connected {
            let people = both(relay::invoke("e2ee.people", &()), relay::invoke("e2ee.devices", &()));
            let ((people, devices), (protection, transfer)) = both(people, both(relay::invoke("protection.get", &()), transfer)).await;
            (people?, Some(devices?), protection?, transfer?)
        } else {
            (People::default(), None, None, transfer.await?)
        };
        rx::batch(|| {
            self.status.set(Some(status));
            self.people.set(Rc::new(people.people));
            self.devices.set(devices);
            self.protection.set(protection);
            self.transfer.set(Some(transfer));
            self.pending.clear();
        });
        Ok(())
    }

    /// Shows or hides a person's devices.
    pub fn toggle(&self, user: &Str) {
        if !self.expanded.remove(user) {
            self.expanded.insert(user.clone());
        }
    }

    /// Shows everyone whose new code waits for a decision.
    pub fn review_changes(&self) {
        rx::batch(|| {
            for person in self.people.get_untracked().iter().filter(|person| person.needs_review) {
                self.expanded.insert(person.user_id.clone());
            }
        });
    }

    /// Something about one device. Its buttons stay off until the core tells of the change, 10 seconds at most.
    pub async fn device_action(&'static self, method: &'static str, (user, device): (Str, Str), more: &[(&str, &Str)]) -> bool {
        let key = (user.clone(), device.clone());
        rx::batch(|| {
            self.pending.insert(key.clone());
            self.error.set(None);
        });
        let mut params = json!({"user_id": user, "device_id": device});
        more.iter().for_each(|(name, value)| params[*name] = json!(value));
        let answer = relay::invoke::<Value>(method, &params).await;
        let done = answer.is_ok();
        match answer {
            Ok(_) => view::spawn(async move {
                host::timers::sleep(ACTION_WAIT_MS).await;
                self.pending.remove(&key);
            }),
            Err(refused) => rx::batch(|| {
                self.pending.remove(&key);
                self.error.set(Some(refused));
            }),
        }
        done
    }

    /// Asks, and shows a refusal.
    pub async fn call(&self, method: &'static str, params: Value) -> bool {
        self.error.set(None);
        let answer = relay::invoke::<Value>(method, &params).await;
        let done = answer.is_ok();
        if let Err(refused) = answer {
            self.error.set(Some(refused));
        }
        done
    }
    /// The same, without waiting.
    pub fn tell(&'static self, method: &'static str, params: Value) {
        view::spawn(async move { let _ = self.call(method, params).await; });
    }

    pub fn status(&self) -> Option<Rc<E2eeStatus>> {
        self.status.get()
    }
    pub fn people(&self) -> Rc<Vec<E2eePerson>> {
        self.people.get()
    }
    pub fn devices(&self) -> Option<Rc<E2eeOwnDevices>> {
        self.devices.get()
    }
    pub fn protection(&self) -> Option<Rc<ProtectionState>> {
        self.protection.get()
    }
    pub fn backup(&self) -> Rc<BackupEvent> {
        self.backup.get()
    }
    pub fn transfer(&self) -> Option<Rc<TransferState>> {
        self.transfer.get()
    }
    pub fn is_expanded(&self, user: &Str) -> bool {
        self.expanded.contains(user)
    }
    pub fn is_pending(&self, user: &Str, device: &Str) -> bool {
        self.pending.contains(&(user.clone(), device.clone()))
    }
    pub fn error(&self) -> Option<RelayError> {
        self.error.get()
    }
}
