// SPDX-License-Identifier: AGPL-3.0-or-later
// From the small parts of LexicalChannelTextareaContent.tsx

use base::tr;
use css::InputWrapper as wrapper_styles;
use editor::composer::slash_slot_plugin::SlotResolvers;
use shared::controls::FLX;
use state::forum::forum_channel_utils::get_post_forum;
use state::channel::channel_utils::get_dm_display_name;
pub use state::slots::{ChannelTextareaControls, EmbeddedComposer};
use std::rc::Rc;
use state::{channels, guilds, users, Channel};
use view::prelude::*;

pub fn section(content: Node, class_name: &'static str) -> Node {
    jsx! {
        <flx-channel-textarea-section className={cx![FLX, wrapper_styles::stackSection, class_name]}
            data-flx="channel.lexical-channel-textarea-content.render-section.flx-channel-textarea-section">
            {content}
        </flx-channel-textarea-section>
    }
}

pub fn action_row(content: Node, name: &'static str) -> Node {
    jsx! { <div className={wrapper_styles::composerActionRow} data-flx={name}>{content}</div> }
}

pub fn slot_resolvers(channel: &Channel) -> SlotResolvers {
    let guild_id = channel.guild_id;
    let find = |find: fn(base::Id, &str) -> Option<base::Id>| {
        Some(Callback::new(move |query: String| {
            let found = rx::untracked(|| find(guild_id?, &query.to_lowercase()));
            found.map(|id| Rc::from(id.to_string()))
        }))
    };
    SlotResolvers {
        resolve_user: Some(Callback::new(|query: String| {
            rx::untracked(|| users().get_user_by_tag(&query)).map(|user| Rc::from(user.id.to_string()))
        })),
        resolve_channel: find(|guild_id, query| {
            let channels = channels().get_guild_channels(guild_id);
            let found = channels.iter().find(|channel| channel.name.as_deref().unwrap_or_default().to_lowercase() == *query);
            found.map(|channel| channel.id)
        }),
        resolve_role: find(|guild_id, query| {
            let roles = guilds().get_guild_roles(guild_id, false);
            roles.iter().find(|role| role.name.to_lowercase() == *query).map(|role| role.id)
        }),
    }
}

pub fn placeholder_text(channel: &Channel, disabled: bool) -> Str {
    if disabled {
        tr!("You do not have permission to send messages in this channel.")
    } else if get_post_forum(channel).is_some() {
        // `ThreadComposerArea` gives this one.
        tr!("Send a message in \"{name}\"", name = channel.name.clone().unwrap_or_default())
    } else if channel.guild_id.is_some() {
        let name = channel.name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| tr!("channel"));
        tr!("Message #{channelName}", channelName = name)
    } else if channel.is_dm() {
        tr!("Message @{userName}", userName = get_dm_display_name(channel))
    } else {
        tr!("Message {groupName}", groupName = get_dm_display_name(channel))
    }
}
