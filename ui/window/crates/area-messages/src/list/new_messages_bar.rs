// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/NewMessagesBar.tsx

use base::tr;
use css::ChannelMessages as styles;
use icons::{CheckIcon, Weight};
use state::user::date_formatting::get_formatted_compact_date_time;
use ui::i18n::Trans;
use view::prelude::*;

#[component]
pub fn NewMessagesBar(
    unread_count: u32,
    oldest_unread_message_timestamp: f64,
    is_estimated: bool,
    on_jump_to_oldest_unread: Callback,
    on_jump_to_new_messages: Callback,
) -> Node {
    let compact_time = get_formatted_compact_date_time(oldest_unread_message_timestamp);
    let label = if is_estimated {
        let text = tr!("{unread_count, number}+ new messages since {compact_time}", unread_count, compact_time);
        jsx! { <>{text}</> }
    } else {
        let text = tr!(
            "{unread_count, plural, one {# new message} other {# new messages}} since {compact_time}",
            unread_count,
            compact_time
        );
        jsx! { <Trans>{text}</Trans> }
    };
    jsx! {
        <div className={styles::newMessagesBarBanner} data-flx="channel.new-messages-bar.new-messages-bar">
            <button type="button" className={styles::newMessagesBarBannerText}
                onClick={move || on_jump_to_oldest_unread.run()} aria-label={tr!("Jump to first unread message")}
                data-flx="channel.new-messages-bar.new-messages-bar-text.jump-to-oldest-unread.button">
                {label}
            </button>
            <button type="button" className={styles::newMessagesBarBannerAction}
                onClick={move || on_jump_to_new_messages.run()}
                data-flx="channel.new-messages-bar.new-messages-bar-action.jump-to-new-messages.button">
                <span data-flx="channel.new-messages-bar.span">{tr!("Mark as read")}</span>
                <CheckIcon weight={Weight::Bold} size={16} data-flx="channel.new-messages-bar.check-icon" />
            </button>
        </div>
    }
}
