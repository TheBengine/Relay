// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/RelayGroupInvitations.ts

//! Invitations to groups of the Friends service. Such a group is joined only by accepting; it then arrives in the
//! list of direct messages by itself.

use host::relay::{self, RelayError};
use rx::{Obs, ObsSet};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::Cell;
use view::Str;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct InvitationUser {
    pub username: Str,
    #[serde(default)]
    pub global_name: Option<Str>,
}
impl InvitationUser {
    pub fn name(&self) -> &Str {
        self.global_name.as_ref().filter(|name| !name.is_empty()).unwrap_or(&self.username)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct GroupInvitation {
    pub channel_id: Str,
    pub name: Str,
    pub inviter: InvitationUser,
}

pub struct RelayGroupInvitations {
    list: Obs<Vec<GroupInvitation>>,
    answering: ObsSet<Str>,
    error: Obs<Option<RelayError>>,
    started: Cell<bool>,
}

rx::store! {
    pub fn relay_group_invitations() -> RelayGroupInvitations = RelayGroupInvitations {
        list: Obs::new(Vec::new()),
        answering: ObsSet::new(),
        error: Obs::new(None),
        started: Cell::new(false),
    };
}

impl RelayGroupInvitations {
    /// Safe to call again.
    pub fn start(&'static self) {
        if self.started.get() || !relay::is_connected() {
            return;
        }
        self.started.set(true);
        std::mem::forget(relay::on_topic("people", |value| {
            if let Some(Ok(list)) = value.get("group_invitations").map(Vec::deserialize) {
                self.list.set(list);
            }
        }));
        view::spawn(async {
            // Refused without a sign-in to the Friends service: nothing to show.
            if let Ok(list) = relay::invoke::<Option<Vec<GroupInvitation>>>("people.groupInvitations", &()).await {
                self.list.set(list.unwrap_or_default());
            }
        });
    }

    pub fn answer(&'static self, channel: Str, accept: bool) {
        rx::batch(|| {
            self.error.set(None);
            self.answering.insert(channel.clone());
        });
        view::spawn(async move {
            let params = json!({"channel_id": channel, "accept": accept});
            let answer = relay::invoke::<Value>("people.answerGroupInvitation", &params).await;
            rx::batch(|| {
                match answer {
                    Ok(_) => self.list.update(|list| list.retain(|invitation| invitation.channel_id != channel)),
                    Err(refused) => self.error.set(Some(refused)),
                }
                self.answering.remove(&channel);
            });
        });
    }

    pub fn list(&self) -> Vec<GroupInvitation> {
        self.list.get()
    }
    pub fn count(&self) -> usize {
        self.list.with(Vec::len)
    }
    pub fn is_answering(&self, channel: &Str) -> bool {
        self.answering.contains(channel)
    }
    pub fn error(&self) -> Option<RelayError> {
        self.error.get()
    }
}
