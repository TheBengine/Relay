// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/messaging/RelayForwardNotice.tsx

//! Shown in the forward window when an end-to-end encrypted message is about to be copied to a community that is not:
//! the copy is sent the way that community's other messages are, so the people who run it can read it.

use super::forward_default_destinations::ForwardDestination;
use super::use_forward_destinations::find_direct_message_channel;
use base::Id;
use state::relay::relay_messaging::{relay_messaging, Level};
use state::{channels, guilds, Channel, Message};
use std::rc::Rc;
use ui::warning_alert::WarningAlert;
use view::prelude::*;

const RELAY_FEATURE_OPEN: &str = "RELAY_OPEN";

fn channel_of(destination: ForwardDestination) -> Option<Rc<Channel>> {
    match destination {
        ForwardDestination::Channel(id) => channels().get_channel(id),
        ForwardDestination::User(id) => find_direct_message_channel(id),
    }
}

fn is_open(channel: &Channel) -> bool {
    match channel.guild_id {
        Some(guild) => guilds().get_guild(guild).is_some_and(|guild| guild.has_feature(RELAY_FEATURE_OPEN)),
        None => relay_messaging().direct_level(channel.id) == Some(Level::Open),
    }
}

#[component]
pub fn RelayForwardNotice(message: Rc<Message>, selected: Vec<ForwardDestination>) -> Node {
    let chosen: Vec<Rc<Channel>> = selected.iter().copied().filter_map(channel_of).collect();
    let direct: Vec<Id> = chosen.iter().filter(|channel| channel.guild_id.is_none()).map(|channel| channel.id).collect();
    use_effect(direct.clone(), move || {
        for id in direct {
            relay_messaging().load_direct(id);
        }
    });
    let is_encrypted = message.relay.as_ref().is_some_and(|mark| matches!(&*mark.protection, "protected" | "recovered"));
    if !is_encrypted || !chosen.iter().any(|channel| is_open(channel)) {
        return Node::Empty;
    }
    jsx! {
        <WarningAlert title="Not end-to-end encrypted there">
            "This message is end-to-end encrypted, but at least one place you chose is not. The people who run that community can read what you forward to it."
        </WarningAlert>
    }
}
