// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelChatReveal.ts

#[derive(Default)]
pub struct ChannelChatRevealStore {}

rx::store!(pub fn channel_chat_reveal() -> ChannelChatRevealStore = ChannelChatRevealStore::default(););
