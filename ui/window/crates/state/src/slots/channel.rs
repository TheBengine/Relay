// SPDX-License-Identifier: AGPL-3.0-or-later

use base::{Id, Str};

/// A link of a message or a channel: inside the window if it leads there, otherwise in the browser.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenLink {
    pub url: Str,
    pub guild_id: Option<Id>,
}

crate::slots! {
    /// Goes to a path in place of the present one (`RouterUtils.replaceWith`).
    pub REPLACE_ROUTE(Str);
    /// The path the browser's history stands at.
    pub ROUTER_PATH(()) -> Option<Str>;
    /// "Back" stops here (`HistoryAdapter.markBoundary`).
    pub MARK_HISTORY_BOUNDARY(());
    /// `openInAppOrExternalUrl`
    pub OPEN_LINK(OpenLink);
    /// `ContextMenuCommands.close` and `PopoutCommands.closeAll`
    pub CLOSE_MENUS(());
    /// Picture in picture, voice, stages and webhooks forget a channel.
    pub CHANNEL_GONE(Id);
    /// `Notification.handleChannelSelect`: its system notifications go away.
    pub NOTIFICATIONS_OF_CHANNEL_SEEN(Id);
}
