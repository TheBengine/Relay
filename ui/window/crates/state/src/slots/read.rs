// SPDX-License-Identifier: AGPL-3.0-or-later

use base::wire::ChannelMention;
use base::{Id, Str};
use std::rc::Rc;

// Asked while a store follows what it reads: the owner reads its own observable values, and fills these in `register()`.
/// Text of a message for a notification (`spoken`: for reading aloud).
#[derive(Clone)]
pub struct PlaintextPreview {
    pub content: Str,
    pub channel_id: Id,
    pub mention_channels: Rc<[ChannelMention]>,
    pub spoken: bool,
}

crate::slots! {
    /// `renderMarkdownPreview`; crate `markdown` fills it.
    pub PLAINTEXT_PREVIEW(PlaintextPreview) -> Str;
    /// `Window.focused`
    pub WINDOW_IS_FOCUSED(()) -> bool;
    /// `MediaViewer.isOpen`
    pub MEDIA_VIEWER_IS_OPEN(()) -> bool;
    /// `CompactVoiceCallHeight.getExpandedForKey(getGuildVoiceCallExpansionKey(channelId), true)`
    pub GUILD_VOICE_CALL_IS_EXPANDED(Id) -> bool;
    /// `VoiceCallFullscreen.activeScopeKey`: `guild-voice:<channel>` or `dm-call:<channel>`
    pub CALL_FULLSCREEN_SCOPE_KEY(()) -> Option<Str>;
}
