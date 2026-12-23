// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/MoveToChannelSubmenu.tsx

use crate::commands::voice_state_commands::bulk_move_connections;
use crate::engine::media_engine::{media_engine, ConnectOptions};
use base::wire::Field;
use base::{tr, Id, Permissions};
use host::log::Logger;
use ::state::member::guild_member_commands::{self, show_voice_member_moderation_failed_modal, MemberUpdateParams};
use ::state::notification::auto_ack_visibility::is_guild_voice_like_channel_type;
use ::state::permissions::permission::On;
use ::state::{channels, permission, users, voice_states};
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use view::prelude::*;

const LOGGER: Logger = Logger::new("MoveToChannelSubmenu");

/// Whom the submenu moves.
#[derive(Clone, PartialEq, Debug)]
pub enum Moved {
    /// The person, or only this connection.
    One(Option<Str>),
    All(Vec<Str>),
}

fn move_to(guild: Id, user: Id, is_self: bool, moved: &Moved, channel: Id) {
    let connection = match moved {
        Moved::All(ids) => return bulk_move_connections(ids, channel),
        Moved::One(connection) => connection.clone(),
    };
    if is_self {
        return media_engine().connect_to_voice_channel(Some(guild), channel, ConnectOptions::default());
    }
    view::spawn(async move {
        let params = MemberUpdateParams {
            channel_id: Field::Is(channel),
            connection_id: connection.map_or(Field::Absent, Field::Is),
            ..Default::default()
        };
        if let Err(error) = guild_member_commands::update(guild, user, params).await {
            LOGGER.error(format!("Failed to move member to channel: {}", error.text()));
            show_voice_member_moderation_failed_modal(&error, tr!("Move to…"));
        }
    });
}

/// The voice channels of the community but the one they are in.
#[component]
pub fn MoveToChannelSubmenu(user: Id, guild: Id, moved: Moved, label: Str, on_close: Callback) -> Node {
    let is_self = users().current_user_id() == Some(user);
    let now_in = voice_states().get_voice_state(Some(guild), user, None).and_then(|state| state.channel_id.cloned());
    let needed = if is_self { Permissions::CONNECT } else { Permissions::MOVE_MEMBERS };
    let all = channels().get_guild_channels(guild);
    let targets = all.iter().filter(|channel| {
        is_guild_voice_like_channel_type(channel.kind)
            && now_in != Some(channel.id)
            && permission().can(needed, On::either(Some(channel.id), Some(guild)))
    });
    let targets: Vec<(Id, Str)> = targets.map(|channel| (channel.id, channel.name.clone().unwrap_or_default())).collect();
    if targets.is_empty() {
        return Node::Empty;
    }
    let list = move |()| {
        let items = targets.iter().map(|(id, name)| {
            let id = *id;
            let go = with!((on_close, moved) move || {
                on_close.run();
                move_to(guild, user, is_self, &moved, id);
            });
            jsx! { <MenuItem key={id} onClick={go}>{name}</MenuItem> }
        });
        jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
    };
    jsx! { <SubMenu label={label} render={list} /> }
}
