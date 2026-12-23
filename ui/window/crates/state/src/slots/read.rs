// SPDX-License-Identifier: AGPL-3.0-or-later

use base::{Id, Str};

// Asked while a store follows what it reads: the owner reads its own observable values, and fills these in `register()`.
crate::slots! {
    /// `Window.focused`
    pub WINDOW_IS_FOCUSED(()) -> bool;
    /// `MediaViewer.isOpen`
    pub MEDIA_VIEWER_IS_OPEN(()) -> bool;
    /// `CompactVoiceCallHeight.getExpandedForKey(getGuildVoiceCallExpansionKey(channelId), true)`
    pub GUILD_VOICE_CALL_IS_EXPANDED(Id) -> bool;
    /// `VoiceCallFullscreen.activeScopeKey`: `guild-voice:<channel>` or `dm-call:<channel>`
    pub CALL_FULLSCREEN_SCOPE_KEY(()) -> Option<Str>;
}
