// SPDX-License-Identifier: AGPL-3.0-or-later
// From the status rail of LexicalChannelTextareaContent.tsx

use super::slowmode_indicator::SlowmodeIndicator;
use super::typing_users::{use_presentable_typing_users, TypingAnnouncer, TypingUsers};
use crate::hooks::use_slowmode::SlowmodeState;
use css::InputWrapper as styles;
use shared::controls::FLX;
use state::Channel;
use std::rc::Rc;
use view::prelude::*;

/// Who is typing, and how long one waits before the next message.
#[component]
pub fn ComposerStatusRail(
    channel: Rc<Channel>,
    slowmode: SlowmodeState,
    /// Not in a composer for something that is no channel yet.
    shows_typing: bool,
    is_autocomplete_visible: bool,
) -> Node {
    let left = use_ref(|| None::<HtmlElement>);
    let is_typing_visible = !use_presentable_typing_users(&channel).is_empty() && shows_typing && !is_autocomplete_visible;
    let duration = f64::from(channel.rate_limit_per_user) * 1000.0;
    jsx! {
        <flx-channel-textarea-status-rail className={cx![FLX, styles::statusRail]}
            data-flx="channel.lexical-channel-textarea-content.flx-channel-textarea-status-rail">
            <flx-channel-textarea-status-rail-left ref={left} className={cx![FLX, styles::statusRailLeft]}
                data-flx="channel.lexical-channel-textarea-content.flx-channel-textarea-status-rail-left">
                {is_typing_visible.then(|| jsx! {
                    <flx-channel-textarea-typing-slot className={cx![FLX, styles::statusTypingSlot]}
                        data-flx="channel.lexical-channel-textarea-content.flx-channel-textarea-typing-slot">
                        <TypingUsers channel={channel.clone()} width_of={ElementRef::from(left)} />
                    </flx-channel-textarea-typing-slot>
                })}
                {shows_typing.then(|| jsx! { <TypingAnnouncer channel={channel.clone()} /> })}
            </flx-channel-textarea-status-rail-left>
            {slowmode.is_enabled.then(|| jsx! {
                <flx-channel-textarea-slowmode-slot className={cx![FLX, styles::statusSlowmodeSlot]}
                    data-flx="channel.lexical-channel-textarea-content.flx-channel-textarea-slowmode-slot">
                    <SlowmodeIndicator
                        slowmode_remaining={slowmode.remaining}
                        slowmode_duration={duration}
                        is_immune={slowmode.is_immune}
                    />
                </flx-channel-textarea-slowmode-slot>
            })}
        </flx-channel-textarea-status-rail>
    }
}
