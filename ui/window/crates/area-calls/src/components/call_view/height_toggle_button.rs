// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/compact_voice_call_view/CompactCallHeightToggleButton.tsx

use super::tile_info::number;
use base::tr;
use css::{CompactVoiceCallView as styles, VoiceCallView as call_styles};
use icons::{ChatTeardropIcon, Weight};
use ::state::input::keybind_commands::KeybindCommand;
use ::state::input_keybind;
use ui::keybind_hint::TooltipWithKeybind;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

/// Shows and hides the chat below the call.
#[component]
pub fn CompactCallHeightToggleButton(is_chat_hidden: bool, unread_count: u32, call_view_id: Str, on_toggle: Callback) -> Node {
    let label = if !is_chat_hidden {
        tr!("Hide chat")
    } else if unread_count > 0 {
        tr!("Show chat with {count, plural, one {# unread message} other {# unread messages}}", count = unread_count)
    } else {
        tr!("Show chat")
    };
    let badge: Str = if unread_count > 9 { format!("{}+", number(9)).into() } else { number(unread_count as usize) };
    let tooltip = with!((label) move || {
        let combo = input_keybind().get_by_action(KeybindCommand::VoiceToggleCompactCallView).combo;
        jsx! { <TooltipWithKeybind label={label.clone()} combo={Some(combo)} /> }
    });
    jsx! {
        <div className={cx![styles::heightToggleButtonWrap, call_styles::voiceChrome]} data-voice-call-corner="true"
            data-flx="voice.compact-voice-call-view.compact-call-height-toggle-button.height-toggle-button-wrap">
            <div className={styles::heightToggleButtonShell}
                data-flx="voice.compact-voice-call-view.compact-call-height-toggle-button.height-toggle-button-shell">
                <Tooltip text={tooltip} position={TooltipPosition::Top}>
                    <FocusRing offset={-2}>
                        <button type="button" className={styles::heightTogglePill} aria-label={&label}
                            aria-expanded={if is_chat_hidden { "false" } else { "true" }} aria-controls={call_view_id}
                            onClick={move |_: MouseEvent| on_toggle.run()}
                            data-flx="voice.compact-voice-call-view.compact-call-height-toggle-button.height-toggle-pill">
                            <ChatTeardropIcon weight={Weight::Fill} className={styles::heightTogglePillIcon} aria-hidden="true"
                                data-flx="voice.compact-voice-call-view.compact-call-height-toggle-button.chat-teardrop-icon" />
                        </button>
                    </FocusRing>
                </Tooltip>
                {(unread_count > 0).then(|| jsx! {
                    <div className={styles::heightToggleUnreadBadge} aria-hidden="true"
                        data-flx="voice.compact-voice-call-view.compact-call-height-toggle-button.height-toggle-unread-badge">{badge}</div>
                })}
            </div>
        </div>
    }
}
