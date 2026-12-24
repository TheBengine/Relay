// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageAuthorInfo.tsx

use shared::timestamp_with_tooltip::TimestampWithTooltip;
use css::Message as styles;
use state::user::date_formatting::get_formatted_time;
use state::Message;
use std::rc::Rc;
use view::prelude::*;

/// What stands left of a message that continues a group: its time, on hover.
#[component]
pub fn MessageAuthorInfo(message: Rc<Message>) -> Node {
    jsx! {
        <>
            <div className={styles::messageGutterLeft} data-flx="channel.message-author-info.message-gutter-left--2" />
            <TimestampWithTooltip date={message.timestamp} className={styles::messageTimestampHover} copyHidden>
                <span className={styles::textSeparator} data-flx="channel.message-author-info.text-separator">"["</span>
                {get_formatted_time(message.timestamp)}
                <span className={styles::textSeparator} data-flx="channel.message-author-info.text-separator--2">"]"</span>
            </TimestampWithTooltip>
            <div className={styles::messageGutterRight} data-flx="channel.message-author-info.message-gutter-right--2" />
        </>
    }
}
