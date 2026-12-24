// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageAvatar.tsx

use super::author_popout::author_popout;
use super::message_view_context::MESSAGE_VIEW_CONTEXT;
use base::Id;
use shared::avatars::Avatar;
use state::slots::AuthorPopout;
use state::{Message, User};
use std::rc::Rc;
use ui::FocusRing;
use view::prelude::*;

#[component]
pub fn MessageAvatar(
    user: Rc<User>,
    message: Rc<Message>,
    guild_id: Option<Id>,
    size: u32,
    class_name: Str,
    is_hovering: bool,
) -> Node {
    let on_toggle = use_context(&MESSAGE_VIEW_CONTEXT).and_then(|shown| shown.on_popout_toggle);
    let copy = message.is_crosspost_copy();
    let flx = if copy { "channel.message-avatar.crosspost-author-avatar" } else { "channel.message-avatar.avatar" };
    let id = user.id.to_string();
    let child = jsx! {
        <FocusRing>
            <Avatar user={&user} size={size} className={class_name} forceAnimate={is_hovering} guildId={guild_id} data-user-id={id}
                data-guild-id={guild_id.map(|id| id.to_string())} data-flx={flx} />
        </FocusRing>
    };
    // `CrosspostCommunityPopout`: nothing is published to other communities in Relay.
    if copy {
        return child;
    }
    author_popout(AuthorPopout {
        user,
        webhook: message.webhook_id,
        guild: guild_id,
        channel: Some(message.channel_id),
        message: Some(message),
        on_toggle,
        child,
    })
}
