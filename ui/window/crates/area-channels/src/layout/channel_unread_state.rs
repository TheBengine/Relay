// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/utils/{ChannelUnreadState,ChannelListVisibility}.ts

use base::constants::notification_constants::message_notifications;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ChannelUnreadStateInput {
    pub has_unread: bool,
    pub mention_count: u32,
    pub is_muted: bool,
    pub show_faded_unread_on_muted_channels: bool,
    pub unread_badges_level: Option<i64>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ChannelUnreadState {
    pub has_unread_messages: bool,
    pub has_mentions: bool,
    pub is_highlight: bool,
    pub should_show_unread_indicator: bool,
    pub is_unread_indicator_muted: bool,
    pub has_visible_unread: bool,
}

pub fn get_channel_unread_state(context: ChannelUnreadStateInput) -> ChannelUnreadState {
    let unread = context.has_unread;
    let mentions = context.mention_count > 0;
    match context.unread_badges_level {
        Some(level) if level == i64::from(message_notifications::NO_MESSAGES) => {
            ChannelUnreadState { has_unread_messages: unread, ..Default::default() }
        }
        Some(level) if level == i64::from(message_notifications::ONLY_MENTIONS) => ChannelUnreadState {
            has_unread_messages: unread,
            has_mentions: mentions,
            is_highlight: mentions,
            should_show_unread_indicator: unread,
            is_unread_indicator_muted: unread,
            has_visible_unread: mentions || unread,
        },
        Some(level) if level == i64::from(message_notifications::ALL_MESSAGES) => ChannelUnreadState {
            has_unread_messages: unread,
            has_mentions: mentions,
            is_highlight: mentions || unread,
            should_show_unread_indicator: unread,
            is_unread_indicator_muted: false,
            has_visible_unread: mentions || unread,
        },
        _ => {
            let indicator = unread && (!context.is_muted || context.show_faded_unread_on_muted_channels);
            ChannelUnreadState {
                has_unread_messages: unread,
                has_mentions: mentions,
                is_highlight: mentions || unread && !context.is_muted,
                should_show_unread_indicator: indicator,
                is_unread_indicator_muted: indicator && context.is_muted,
                has_visible_unread: mentions || indicator,
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HiddenMutedChannelVisibility {
    pub is_category_muted: bool,
    pub is_channel_muted: bool,
    pub is_selected: bool,
    pub is_connected: bool,
    pub has_visible_unread: bool,
}
pub fn should_show_channel_when_hiding_muted_channels(channel: HiddenMutedChannelVisibility) -> bool {
    channel.is_selected
        || channel.is_connected
        || !(channel.is_category_muted || channel.is_channel_muted)
        || channel.has_visible_unread
}
pub fn should_show_category_when_hiding_muted_channels(has_channels: bool, has_visible_channels: bool) -> bool {
    !has_channels || has_visible_channels
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CollapsedCategoryChannelVisibility {
    pub is_category_muted: bool,
    pub is_selected: bool,
    pub is_connected: bool,
    pub has_visible_unread: bool,
    pub has_mentions: bool,
}
pub fn should_show_channel_in_collapsed_category(channel: CollapsedCategoryChannelVisibility) -> bool {
    let news = if channel.is_category_muted { channel.has_mentions } else { channel.has_visible_unread };
    channel.is_selected || channel.is_connected || news
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muted_channels_show_unread_only_faded() {
        let muted = ChannelUnreadStateInput { has_unread: true, is_muted: true, ..Default::default() };
        assert!(!get_channel_unread_state(muted).has_visible_unread);
        let faded = get_channel_unread_state(ChannelUnreadStateInput { show_faded_unread_on_muted_channels: true, ..muted });
        assert!(faded.should_show_unread_indicator && faded.is_unread_indicator_muted && !faded.is_highlight);
        let mentioned = get_channel_unread_state(ChannelUnreadStateInput { mention_count: 2, ..muted });
        assert!(mentioned.is_highlight && mentioned.has_visible_unread && !mentioned.should_show_unread_indicator);
    }

    #[test]
    fn a_closed_muted_category_shows_only_mentions() {
        let channel = CollapsedCategoryChannelVisibility {
            is_category_muted: true,
            is_selected: false,
            is_connected: false,
            has_visible_unread: true,
            has_mentions: false,
        };
        assert!(!should_show_channel_in_collapsed_category(channel));
        assert!(should_show_channel_in_collapsed_category(CollapsedCategoryChannelVisibility { has_mentions: true, ..channel }));
        assert!(should_show_channel_in_collapsed_category(CollapsedCategoryChannelVisibility { is_category_muted: false, ..channel }));
    }
}
