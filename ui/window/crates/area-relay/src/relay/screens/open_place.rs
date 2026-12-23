// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/screens/openPlace.ts

//! After joining, Relay names the new community, and the invitation's channel when it had one.
//! The community reaches the page a moment later, so this waits for it before going there.
//! A voice channel is only shown: joining the call stays the person's own click.

use base::Id;
use serde::Deserialize;
use serde_json::Value;
use state::{channels, guilds};
use std::cell::RefCell;
use view::Timer;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Place {
    pub guild_id: Id,
    #[serde(default)]
    pub channel_id: Option<Id>,
}

impl Place {
    pub fn of(value: Option<&Value>) -> Option<Self> {
        Self::deserialize(value?).ok()
    }
}

const WAIT_MS: i32 = 15_000;
const STEP_MS: i32 = 200;

thread_local! { static PENDING: RefCell<Option<Timer>> = const { RefCell::new(None) }; }

pub fn open_place(place: Place) {
    // A slow invitation must not pull the person back from a newer one.
    PENDING.take();
    attempt(place, 0);
}

fn attempt(place: Place, waited: i32) {
    let guild = guilds().get_guild(place.guild_id).is_some();
    let channel = place.channel_id.filter(|id| channels().get_channel(*id).is_some());
    // Wait for the community, and a little longer for the named channel.
    if guild && (channel.is_some() || place.channel_id.is_none() || waited >= WAIT_MS / 3) {
        let path = match channel {
            Some(channel) => format!("/channels/{}/{channel}", place.guild_id),
            None => format!("/channels/{}", place.guild_id),
        };
        router::transition_to(&path);
    } else if waited < WAIT_MS {
        PENDING.set(Some(Timer::after(STEP_MS, move || attempt(place, waited + STEP_MS))));
    }
}
