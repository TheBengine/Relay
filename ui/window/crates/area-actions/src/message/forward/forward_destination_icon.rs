// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardDestinationIcon.tsx

use super::use_forward_destinations::ForwardDestinationOption;
use base::constants::channel_constants::channel_types;
use shared::avatars::{Avatar, StatusAwareAvatar};
use shared::channel_origin_icon::{ChannelBadgedIcon, ChannelOriginIcon};
use shared::controls::group_dm_avatar;
use state::users;
use view::prelude::*;

const DESTINATION_ICON_SIZE: u32 = 32;

#[component]
pub fn ForwardDestinationIcon(option: ForwardDestinationOption) -> Node {
    if let Some(user) = option.user {
        return jsx! { <StatusAwareAvatar user={user} size={DESTINATION_ICON_SIZE} /> };
    }
    let Some(channel) = option.channel else { return Node::Empty };
    let size = f64::from(DESTINATION_ICON_SIZE);
    let me = users().current_user().filter(|_| channel.kind == channel_types::DM_PERSONAL_NOTES);
    match (channel.kind, me) {
        (channel_types::GROUP_DM, _) => group_dm_avatar(&channel, DESTINATION_ICON_SIZE),
        (_, Some(me)) => jsx! {
            <ChannelBadgedIcon channel={channel} size={size}>
                <Avatar user={me} size={DESTINATION_ICON_SIZE} data-flx="messaging.forward-destination-icon.render-personal-notes-icon.avatar" />
            </ChannelBadgedIcon>
        },
        _ => jsx! { <ChannelOriginIcon channel={channel} size={size} /> },
    }
}
