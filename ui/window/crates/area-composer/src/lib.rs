// SPDX-License-Identifier: AGPL-3.0-or-later

//! P7: composer.

pub mod components;
pub mod hooks;
pub mod lexical;
pub mod textarea;
pub mod typing;
pub mod utils;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    use state::slots;
    slots::CHANNEL_TEXTAREA.fill(|(channel, input_suppressed)| {
        view::jsx! { <components::channel_textarea::ChannelTextarea channel={channel} input_suppressed={input_suppressed} /> }
    });
    slots::EDITING_MESSAGE_INPUT.fill(|slots::EditingMessageInput { channel, message, on_cancel, on_submit }| {
        let key = message.id;
        view::jsx! {
            <components::editing_message_input::EditingMessageInput
                key={key} channel={channel} message={message} on_cancel={on_cancel} on_submit={on_submit} />
        }
    });
}
