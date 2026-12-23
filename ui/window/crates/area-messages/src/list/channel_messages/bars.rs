// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessages.tsx: JumpToPresentBar and LoadErrorBar

use base::tr;
use css::ChannelMessages as styles;
use ui::button::Button;
use view::prelude::*;

const JUMP_START_TIMEOUT_MS: i32 = 1500;

#[component]
pub fn JumpToPresentBar(loading_more: bool, landed_at_live_edge: bool, on_jump_to_present: Callback) -> Node {
    let pressed = use_state(|| false);
    let saw_load = use_ref(|| false);
    use_effect((pressed.get(), loading_more), move || {
        if !pressed.get() {
            return None;
        }
        if loading_more {
            saw_load.set(true);
            return None;
        }
        if saw_load.replace(false) {
            pressed.set(false);
            return None;
        }
        Some(Timer::after(JUMP_START_TIMEOUT_MS, move || pressed.set(false)))
    });
    let jump_is_active = pressed.get() || (loading_more && landed_at_live_edge);
    let handle_jump = move || {
        if jump_is_active {
            return;
        }
        saw_load.set(false);
        pressed.set(true);
        on_jump_to_present.run();
    };
    jsx! {
        <div className={cx![styles::newMessagesBar, styles::messageBottomPill, styles::jumpToPresentBar]}
            aria-busy={jump_is_active} data-flx="channel.messages.jump-to-present-bar">
            <span className={styles::newMessagesBarText} data-flx="channel.messages.jump-to-present-bar.new-messages-bar-text">
                {tr!("You're viewing older messages")}
            </span>
            <Button compact={true} fitContent={true} className={styles::newMessagesBarAction} onClick={handle_jump}
                submitting={jump_is_active} disabled={jump_is_active}
                data-flx="channel.messages.jump-to-present-bar.new-messages-bar-action">
                {tr!("Jump to present")}
            </Button>
        </div>
    }
}

#[component]
pub fn LoadErrorBar(loading: bool, on_retry: Callback) -> Node {
    jsx! {
        <div aria-busy={loading} className={cx![styles::newMessagesBar, styles::messageBottomPill, styles::loadErrorBar]}
            data-flx="channel.messages.load-error-bar">
            <span className={styles::newMessagesBarText} data-flx="channel.messages.load-error-bar.new-messages-bar-text">
                {tr!("Messages failed to load")}
            </span>
            <Button compact={true} fitContent={true} className={styles::newMessagesBarAction} disabled={loading}
                submitting={loading} onClick={move || on_retry.run()}
                data-flx="channel.messages.load-error-bar.new-messages-bar-action">
                {tr!("Try again")}
            </Button>
        </div>
    }
}
