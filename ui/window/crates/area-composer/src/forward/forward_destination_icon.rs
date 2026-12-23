// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardDestinationIcon.tsx

use super::use_forward_destinations::ForwardDestinationOption;
use base::constants::channel_constants::channel_types;
use shared::avatars::{Avatar, StatusAwareAvatar};
use shared::channel_origin_icon::{ChannelBadgedIcon, ChannelOriginIcon};
use state::{slots, users};
use view::prelude::*;

const DESTINATION_ICON_SIZE: u32 = 32;

pub fn forward_destination_icon(option: &ForwardDestinationOption) -> Node {
    if let Some(user) = &option.user {
        return jsx! { <StatusAwareAvatar user={user.clone()} size={DESTINATION_ICON_SIZE} /> };
    }
    let Some(channel) = option.channel.clone() else { return Node::Empty };
    let size = f64::from(DESTINATION_ICON_SIZE);
    match (channel.kind, users().current_user()) {
        (channel_types::GROUP_DM, _) => {
            slots::GROUP_DM_AVATAR.call(slots::GroupAvatar { channel, size: DESTINATION_ICON_SIZE })
        }
        (channel_types::DM_PERSONAL_NOTES, Some(user)) => jsx! {
            <ChannelBadgedIcon channel={channel} size={size}>
                <Avatar user={user} size={DESTINATION_ICON_SIZE}
                    data-flx="messaging.forward-destination-icon.render-personal-notes-icon.avatar" />
            </ChannelBadgedIcon>
        },
        _ => jsx! { <ChannelOriginIcon channel={channel} size={size} /> },
    }
}
