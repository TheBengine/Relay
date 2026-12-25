// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/RelayRoute.ts

//! Which way Relay reaches the server of the community on screen. The core
//! measures it and says on topic `connection.route` when the words change.

use base::Id;
use host::relay;
use rx::Obs;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use view::Str;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteQuality {
    Good,
    Fair,
    Poor,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RouteLine {
    pub headline: Str,
    pub quality: RouteQuality,
    pub explanation: Str,
}

#[derive(Deserialize)]
struct RouteAnswer {
    guild_id: Option<String>,
    line: Option<RouteLine>,
}

pub struct RelayRoute {
    line: Obs<Option<RouteLine>>,
    /// The community asked about; the inner None is the Friends service.
    guild: RefCell<Option<Option<String>>>,
    subscribed: Cell<bool>,
}

rx::store! {
    pub fn relay_route() -> RelayRoute = RelayRoute {
        line: Obs::new(None),
        guild: RefCell::new(None),
        subscribed: Cell::new(false),
    };
}

impl RelayRoute {
    pub fn line(&self) -> Option<RouteLine> {
        self.line.get()
    }

    /// `guild` None: friends and direct messages, which the Friends service carries.
    pub fn watch(&'static self, guild: Option<Id>) {
        let guild = guild.map(|id| id.to_string());
        if !relay::is_connected() || self.guild.borrow().as_ref() == Some(&guild) {
            return;
        }
        self.guild.replace(Some(guild.clone()));
        if !self.subscribed.replace(true) {
            std::mem::forget(relay::on_topic("connection.route", move |answer| self.receive(answer)));
        }
        view::spawn(async move {
            // A Relay from before this sign refuses: there is nothing to show.
            if let Ok(answer) = relay::invoke::<Value>("connection.route.watch", &json!({ "guild_id": guild })).await {
                self.receive(&answer);
            }
        });
    }

    fn receive(&self, answer: &Value) {
        let Ok(answer) = RouteAnswer::deserialize(answer) else { return };
        // An answer about the community that was on screen before comes too late.
        if self.guild.borrow().as_ref() == Some(&answer.guild_id) {
            self.line.set(answer.line);
        }
    }
}
