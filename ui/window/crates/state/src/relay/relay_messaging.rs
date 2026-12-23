// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/messaging/RelayMessaging.ts

//! Why a message is waiting (Relay holds a send back until encryption is ready), and how a community protects
//! its messages.

use base::{Id, Str};
use host::relay;
use rx::{Obs, ObsMap, ObsSet};
use serde::Deserialize;
use serde_json::json;
use std::cell::Cell;

#[derive(Clone, Debug, PartialEq)]
pub struct SendWait {
    pub wait: Str,
    pub headline: Str,
    pub next: Str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Protected,
    Open,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    #[default]
    Protected,
    NeedsDecision,
    Accepted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Protection {
    pub level: Level,
    #[serde(default)]
    pub revision: i64,
    #[serde(default)]
    pub standing: Standing,
}

pub struct RelayMessaging {
    /// Channel to the wait shown above its composer.
    waits: ObsMap<Id, SendWait>,
    protections: ObsMap<Id, Protection>,
    /// A direct conversation to the community it is in, and what Relay said about it.
    direct: ObsMap<Id, (Option<Id>, Level)>,
    /// Community and revision that the person chose to keep encrypted this run.
    kept: ObsSet<(Id, i64)>,
    busy: Obs<bool>,
    started: Cell<bool>,
}

rx::store! {
    pub fn relay_messaging() -> RelayMessaging = RelayMessaging {
        waits: ObsMap::new(),
        protections: ObsMap::new(),
        direct: ObsMap::new(),
        kept: ObsSet::new(),
        busy: Obs::new(false),
        started: Cell::new(false),
    };
}

impl RelayMessaging {
    /// Listens to the core. Safe to call again.
    pub fn start(&'static self) {
        if self.started.get() || !relay::is_connected() {
            return;
        }
        self.started.set(true);
        #[derive(Deserialize)]
        struct Waiting {
            channel_id: Id,
            wait: Option<Str>,
            headline: Option<Str>,
            next: Option<Str>,
        }
        std::mem::forget(relay::on_topic("messaging.sendWait", |value| {
            let Ok(told) = Waiting::deserialize(value) else { return };
            let given = |text: Option<Str>| text.filter(|text| !text.is_empty());
            match (given(told.wait), given(told.headline)) {
                (Some(wait), Some(headline)) => {
                    self.waits.insert(told.channel_id, SendWait { wait, headline, next: told.next.unwrap_or_default() });
                }
                _ => self.dismiss_wait(told.channel_id),
            }
        }));
        std::mem::forget(relay::on_topic("messaging.protection", |value| {
            let Some(guild) = value.get("guild_id").and_then(|id| Id::parse(id.as_str()?)) else { return };
            match Protection::deserialize(value) {
                Ok(protection) => drop(self.protections.insert(guild, protection)),
                // The Encryption page names only the community: ask again.
                Err(_) => self.ask(guild),
            }
        }));
    }

    pub fn wait_of(&self, channel: Id) -> Option<SendWait> {
        self.waits.get(&channel)
    }

    pub fn dismiss_wait(&self, channel: Id) {
        self.waits.remove(&channel);
    }

    pub fn protection_of(&self, guild: Id) -> Option<Protection> {
        self.protections.get(&guild)
    }

    /// The community a direct conversation is in, once Relay has said it.
    pub fn guild_of_direct(&self, channel: Id) -> Option<Id> {
        self.direct.get(&channel).and_then(|(guild, _)| guild)
    }

    /// How a direct conversation is protected; `None` until Relay has said it.
    pub fn direct_level(&self, channel: Id) -> Option<Level> {
        let (guild, level) = self.direct.get(&channel)?;
        Some(guild.and_then(|guild| self.protection_of(guild)).map_or(level, |protection| protection.level))
    }

    /// Asks Relay once per community; the core tells of changes afterwards.
    pub fn load(&'static self, guild: Id) {
        self.start();
        if !rx::untracked(|| self.protections.contains(&guild)) {
            self.ask(guild);
        }
    }

    fn ask(&'static self, guild: Id) {
        view::spawn(async move {
            if let Ok(protection) = relay::invoke::<Protection>("messaging.protection", &json!({"guild_id": guild})).await {
                self.protections.insert(guild, protection);
            }
        });
    }

    /// The same for a direct conversation, which follows the server it is on.
    pub fn load_direct(&'static self, channel: Id) {
        #[derive(Deserialize)]
        struct Direct {
            guild_id: Option<Id>,
            #[serde(flatten)]
            protection: Protection,
        }
        self.start();
        if rx::untracked(|| self.direct.contains(&channel)) {
            return;
        }
        view::spawn(async move {
            let Ok(direct) = relay::invoke::<Direct>("messaging.protection", &json!({"channel_id": channel})).await else { return };
            rx::batch(|| {
                self.direct.insert(channel, (direct.guild_id, direct.protection.level));
                if let Some(guild) = direct.guild_id {
                    self.protections.insert(guild, direct.protection);
                }
            });
        });
    }

    fn choose(&'static self, method: &'static str, guild: Id) {
        self.busy.set(true);
        view::spawn(async move {
            let answer = relay::invoke::<Protection>(method, &json!({"guild_id": guild})).await;
            rx::batch(|| {
                if let Ok(protection) = answer {
                    self.protections.insert(guild, protection);
                }
                self.busy.set(false);
            });
        });
    }

    /// Accepts the announced revision: messages here are sent without end-to-end encryption.
    pub fn allow_plain(&'static self, guild: Id) {
        self.choose("messaging.allowPlain", guild);
    }

    /// Takes the acceptance back.
    pub fn keep_encrypted(&'static self, guild: Id) {
        self.choose("messaging.keepEncrypted", guild);
    }

    pub fn busy(&self) -> bool {
        self.busy.get()
    }

    /// Hides the choice for this revision until the next start.
    pub fn keep(&self, guild: Id, revision: i64) {
        self.kept.insert((guild, revision));
    }

    pub fn is_kept(&self, guild: Id, revision: i64) -> bool {
        self.kept.contains(&(guild, revision))
    }
}
