// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelTextarea.tsx

use super::lexical_channel_textarea_content::LexicalChannelTextareaContent;
use base::Permissions;
use state::{guild_members, permission, slots, users, Channel};
use std::rc::Rc;
use view::prelude::*;

/// `input_suppressed`: a call covers it.
#[component]
pub fn ChannelTextarea(channel: Rc<Channel>, input_suppressed: bool) -> Node {
    let may_not_send = !channel.is_private()
        && (!permission().can(Permissions::SEND_MESSAGES, &channel)
            || guild_members().is_user_timed_out(channel.guild_id, users().current_user_id()));
    let account_key = users().view_account_key();
    let key = format!("{}:{}", account_key.as_deref().unwrap_or_default(), channel.id);
    let notices = slots::RELAY_COMPOSER_NOTICES.call((channel.id, channel.guild_id));
    jsx! {
        <>
            {notices}
            <LexicalChannelTextareaContent
                key={key}
                account_key={account_key}
                channel={channel}
                disabled={may_not_send}
                input_suppressed={input_suppressed}
            />
        </>
    }
}
