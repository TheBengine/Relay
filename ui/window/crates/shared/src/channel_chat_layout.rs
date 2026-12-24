// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelChatLayout.tsx

use base::tr;
use css::ChannelChatLayout as styles;
use view::prelude::*;

#[component]
pub fn ChannelChatLayout(messages: Node, textarea: Node, #[default(true)] jump_sections: bool) -> Node {
    jsx! {
        <div className={styles::container} data-flx="channel.channel-chat-layout.container">
            <section
                className={styles::messagesArea}
                aria-label={tr!("Messages")}
                data-jump-section={jump_sections.then_some("messages")}
                data-flx="channel.channel-chat-layout.messages-area"
            >
                {messages}
            </section>
            <section
                className={styles::textareaArea}
                aria-label={tr!("Message composer")}
                data-jump-section={jump_sections.then_some("composer")}
                data-flx="channel.channel-chat-layout.textarea-area"
            >
                {textarea}
            </section>
        </div>
    }
}
