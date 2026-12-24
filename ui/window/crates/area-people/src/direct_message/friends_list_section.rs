// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/friends/FriendsListSection.tsx

use css::FriendsListSection as styles;
use view::prelude::*;

#[component]
pub fn ListSection(title: Str, count: usize, children: Node, margin_bottom: bool) -> Node {
    jsx! {
        <>
            <div className={styles::sectionTitle} data-flx="channel.friends.list-section.section-title">{title}{" — "}{count}</div>
            <div className={if margin_bottom { styles::sectionContentWithMargin } else { styles::sectionContent }}
                data-flx="channel.friends.list-section.section-content">
                {children}
            </div>
        </>
    }
}
