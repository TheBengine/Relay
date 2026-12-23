// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/active_now/ActiveNowSidebar.tsx (without what the next start remembers of it)

use super::use_active_friend_voice_states::use_active_friend_voice_states;
use base::{texts, tr};
use css::ActiveNowSidebar as styles;
use state::{privacy_preferences, slots};
use view::prelude::*;

/// Friends who are in a call right now, beside the list of friends.
#[component]
pub fn ActiveNowSidebar() -> Node {
    let active_channels = use_active_friend_voice_states();
    if !privacy_preferences().get_show_active_now() {
        return Node::Empty;
    }
    let content = if active_channels.is_empty() {
        jsx! {
            <div className={styles::emptyState} data-flx="channel.active-now.active-now-sidebar.empty-state">
                <svg
                    stroke="currentColor"
                    fill="none"
                    strokeWidth="2"
                    viewBox="0 0 24 24"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    className={styles::emptyIcon}
                    xmlns="http://www.w3.org/2000/svg"
                    data-flx="channel.active-now.active-now-sidebar.empty-icon"
                >
                    <path d="M4 12h6l-6 8h6" data-flx="channel.active-now.active-now-sidebar.path" />
                    <path d="M14 4h6l-6 8h6" data-flx="channel.active-now.active-now-sidebar.path--2" />
                </svg>
                <span className={styles::emptyTitle} data-flx="channel.active-now.active-now-sidebar.empty-title">
                    {tr!("It's quiet for now...")}
                </span>
                <span className={styles::emptyDescription} data-flx="channel.active-now.active-now-sidebar.empty-description">
                    {tr!("When friends are active in voice channels, their activity will appear here.")}
                </span>
            </div>
        }
    } else {
        let cards = active_channels.into_iter().map(|activity| {
            let key = activity.channel.to_string().into();
            Node::keyed_fragment(Some(key), vec![slots::VOICE_ACTIVITY_CARD.call(activity)])
        });
        jsx! {
            <div className={styles::content} data-flx="channel.active-now.active-now-sidebar.content">
                {cards.collect::<Vec<_>>()}
            </div>
        }
    };
    jsx! {
        <aside className={styles::sidebar} aria-label={tr!(texts::ACTIVE_NOW)} data-flx="channel.active-now.active-now-sidebar.sidebar">
            <div className={styles::header} data-flx="channel.active-now.active-now-sidebar.header">
                <h2 className={styles::headerTitle} data-flx="channel.active-now.active-now-sidebar.header-title">
                    {tr!(texts::ACTIVE_NOW)}
                </h2>
            </div>
            {content}
        </aside>
    }
}
