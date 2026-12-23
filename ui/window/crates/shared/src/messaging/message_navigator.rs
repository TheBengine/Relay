// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageNavigator.ts

use base::constants::jump_constants::jump_types;
use base::Id;
use state::messaging::message_commands::{jump_to_message, JumpToMessageOptions};
use state::messaging::messaging_messages::PendingJumpDispatch;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::navigate_to_message;
use state::{channels, messaging_messages, navigation};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MessageJumpOptions {
    /// On, unless said otherwise.
    pub flash: Option<bool>,
    pub offset: Option<f64>,
    pub return_to_message_id: Option<Id>,
    pub return_channel_id: Option<Id>,
    /// `Some(None)`: certainly none.
    pub return_guild_id: Option<Option<Id>>,
    pub jump_type: Option<&'static str>,
    /// `viewContext: 'favorites'`
    pub in_favorites: bool,
}

fn resolve_guild_id(channel_id: Id, in_favorites: bool) -> Id {
    if in_favorites {
        return Id::FAVORITES;
    }
    channels().get_channel(channel_id).and_then(|channel| channel.guild_id).unwrap_or(Id::ME)
}

fn resolve_return_guild_id(return_channel_id: Option<Id>, explicit: Option<Option<Id>>) -> Option<Id> {
    if let Some(explicit) = explicit {
        return explicit;
    }
    let here = navigation().guild_id();
    match return_channel_id.filter(|id| navigation().channel_id() != Some(*id)) {
        Some(id) => channels().get_channel(id).and_then(|channel| channel.guild_id).or(here),
        None => here,
    }
}

fn resolve_same_channel_return_channel_id(target: Id, options: &MessageJumpOptions) -> Option<Id> {
    let message_id = options.return_to_message_id?;
    let from_address = || navigation().channel_id().filter(|_| navigation().message_id() == Some(message_id));
    options.return_channel_id.or_else(from_address).filter(|id| *id == target)
}

/// Shows a message wherever it is, and lights it up.
pub fn go_to_message(channel_id: Id, message_id: Id, options: MessageJumpOptions) {
    rx::untracked(|| go(channel_id, message_id, options));
}

fn go(channel_id: Id, message_id: Id, options: MessageJumpOptions) {
    let is_same_channel = navigation().channel_id() == Some(channel_id);
    let guild_id = resolve_guild_id(channel_id, options.in_favorites);
    let return_channel_id = resolve_same_channel_return_channel_id(channel_id, &options);
    let return_to_message_id = options.return_to_message_id.filter(|_| return_channel_id.is_some());
    let return_guild_id =
        return_to_message_id.and_then(|_| resolve_return_guild_id(return_channel_id, options.return_guild_id));
    let animated = Some(options.jump_type.unwrap_or(jump_types::ANIMATED));
    let dispatch = PendingJumpDispatch {
        message_id,
        flash: Some(options.flash.unwrap_or(true)),
        offset: options.offset,
        return_to_message_id,
        return_channel_id,
        return_guild_id,
        jump_type: if is_same_channel { animated } else { Some(jump_types::INSTANT) },
    };
    let is_in_thread_panel = navigation().thread_id() == Some(channel_id);
    if is_in_thread_panel || (is_same_channel && navigation().message_id() == Some(message_id)) {
        jump_to_message(JumpToMessageOptions {
            channel_id,
            message_id,
            flash: dispatch.flash,
            offset: dispatch.offset,
            return_to_message_id,
            return_channel_id,
            return_guild_id,
            jump_type: if is_in_thread_panel { animated } else { dispatch.jump_type },
            throw_on_error: false,
        });
        return;
    }
    messaging_messages().set_pending_jump_dispatch(channel_id, dispatch);
    let mode = if is_same_channel { NavigationMode::Replace } else { NavigationMode::Push };
    navigate_to_message(Some(guild_id), channel_id, message_id, mode);
}

/// `/channels/<guild>/<channel>/<message>`: the channel and the message, as they stand there.
pub fn parse_message_path(path: &str) -> Option<(&str, &str)> {
    let mut parts = path.split('/').filter(|part| !part.is_empty());
    (parts.next()? == "channels").then_some(())?;
    parts.next()?;
    Some((parts.next()?, parts.next()?))
}
