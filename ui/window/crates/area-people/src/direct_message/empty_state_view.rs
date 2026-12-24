// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/friends/EmptyStateView.tsx

use css::EmptyStateView as styles;
use icons::UsersThreeIcon;
use view::prelude::*;

#[component]
pub fn EmptyStateView(title: Str, subtitle: Str) -> Node {
    jsx! {
        <div className={styles::container} data-flx="channel.friends.empty-state-view.container">
            <UsersThreeIcon weight="fill" className={styles::icon} data-flx="channel.friends.empty-state-view.icon" />
            <h2 className={styles::title} data-flx="channel.friends.empty-state-view.title">{title}</h2>
            <p className={styles::subtitle} data-flx="channel.friends.empty-state-view.subtitle">{subtitle}</p>
        </div>
    }
}
