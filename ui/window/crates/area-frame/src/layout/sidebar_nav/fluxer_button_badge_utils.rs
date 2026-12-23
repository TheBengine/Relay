// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/FluxerButtonBadgeUtils.ts

#[derive(Clone, Copy, Debug, Default)]
pub struct FluxerButtonBadgeCount {
    pub incoming_friend_request_count: u32,
    pub inline_dms_collapsed: bool,
    pub show_collapsed_unread_dms_badge: bool,
    pub show_incoming_friend_request_badge: bool,
    pub unread_dm_count: u32,
}

pub fn get_fluxer_button_badge_count(input: FluxerButtonBadgeCount) -> u32 {
    let mut count = 0;
    if input.inline_dms_collapsed && input.show_collapsed_unread_dms_badge {
        count += input.unread_dm_count;
    }
    if input.show_incoming_friend_request_badge {
        count += input.incoming_friend_request_count;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_what_is_wanted() {
        let all = FluxerButtonBadgeCount {
            incoming_friend_request_count: 2,
            inline_dms_collapsed: true,
            show_collapsed_unread_dms_badge: true,
            show_incoming_friend_request_badge: true,
            unread_dm_count: 3,
        };
        let count = get_fluxer_button_badge_count;
        assert_eq!(count(all), 5);
        assert_eq!(count(FluxerButtonBadgeCount { inline_dms_collapsed: false, ..all }), 2);
        assert_eq!(count(FluxerButtonBadgeCount { show_incoming_friend_request_badge: false, ..all }), 3);
    }
}
