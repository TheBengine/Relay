// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/skeleton/{GuildSidebarSkeleton,SidebarShellSkeleton}.tsx
// Without SkeletonLayoutMemory: every community waits with the shape the source shows for one never seen.

use css::{GuildSidebarSkeleton as styles, SidebarShellSkeleton as shell};
use shared::controls::FLX;
use shared::skeleton::{block, line, random_from_key, Emphasis};
use view::prelude::*;

const FALLBACK_CATEGORY_CHANNEL_COUNTS: [usize; 4] = [3, 5, 4, 6];

fn channel_row(key: usize, width: f64) -> Node {
    jsx! {
        <flx-app-guild-sidebar-skeleton-channel key={key} className={cx![FLX, styles::row, styles::rowChannel]}
            data-flx="app.skeleton.guild-sidebar-skeleton.guild-channel-skeleton-row.row">
            {block("1.25rem", "1.25rem", css::Skeleton::radiusSm, styles::channelIcon)}
            {line(format!("{width}%"), "0.75rem", Emphasis::Default, "")}
        </flx-app-guild-sidebar-skeleton-channel>
    }
}

fn category_group(key: usize, label_width: f64, channels: Vec<f64>) -> Node {
    jsx! {
        <flx-app-guild-sidebar-skeleton-group key={key} className={cx![FLX, styles::group]}
            data-flx="app.skeleton.guild-sidebar-skeleton.guild-category-skeleton-group.group">
            <flx-app-guild-sidebar-skeleton-category className={cx![FLX, styles::row, styles::rowCategory]}
                data-flx="app.skeleton.guild-sidebar-skeleton.guild-category-skeleton-group.row">
                {line(format!("{label_width}%"), "0.625rem", Emphasis::Muted, "")}
                {block("0.75rem", "0.75rem", css::Skeleton::radiusSm, styles::categoryCaret)}
            </flx-app-guild-sidebar-skeleton-category>
            {channels.into_iter().enumerate().map(|(key, width)| channel_row(key, width)).collect::<Vec<_>>()}
        </flx-app-guild-sidebar-skeleton-group>
    }
}

/// Communities as they may look: five or so rows below each of a few headings.
#[component]
pub fn GuildChannelListSkeleton() -> Node {
    let mut random = random_from_key("guild-sidebar-skeleton-channels");
    let mut categories = Vec::new();
    for (key, count) in FALLBACK_CATEGORY_CHANNEL_COUNTS.into_iter().enumerate() {
        let label_width = 28.0 + random() * 24.0;
        let channels = (0..count).map(|_| 34.0 + random() * 40.0).collect();
        categories.push(category_group(key, label_width, channels));
    }
    jsx! {
        <flx-app-guild-sidebar-skeleton-navigation className={cx![FLX, styles::navigation]} aria-hidden="true"
            data-flx="app.skeleton.guild-sidebar-skeleton.guild-channel-list-skeleton.navigation">
            <flx-app-guild-sidebar-skeleton-top-spacer className={cx![FLX, styles::topSpacer]}
                data-flx="app.skeleton.guild-sidebar-skeleton.guild-channel-list-skeleton.top-spacer" />
            <flx-app-guild-sidebar-skeleton-groups className={cx![FLX, styles::groups]}
                data-flx="app.skeleton.guild-sidebar-skeleton.guild-channel-list-skeleton.groups">
                {categories}
            </flx-app-guild-sidebar-skeleton-groups>
            <flx-app-guild-sidebar-skeleton-bottom-drop-zone className={cx![FLX, styles::bottomDropZone]}
                data-flx="app.skeleton.guild-sidebar-skeleton.guild-channel-list-skeleton.bottom-drop-zone" />
        </flx-app-guild-sidebar-skeleton-navigation>
    }
}

/// Stands where the channel list will be until the community is known.
#[component]
pub fn GuildSidebarSkeleton() -> Node {
    jsx! {
        <flx-app-sidebar-shell-skeleton className={cx![FLX, shell::container]} aria-hidden="true"
            data-flx="app.skeleton.sidebar-shell-skeleton.container">
            <flx-app-sidebar-shell-skeleton-header-frame className={cx![FLX, shell::headerFrame]}
                data-flx="app.skeleton.sidebar-shell-skeleton.header-frame">
                <flx-app-sidebar-shell-skeleton-header className={cx![FLX, shell::header]}
                    data-flx="app.skeleton.sidebar-shell-skeleton.header">
                    {line("55%", "0.75rem", Emphasis::Strong, "")}
                    {block("1rem", "1rem", css::Skeleton::radiusSm, shell::headerCaret)}
                </flx-app-sidebar-shell-skeleton-header>
            </flx-app-sidebar-shell-skeleton-header-frame>
            <flx-app-sidebar-shell-skeleton-content className={cx![FLX, shell::content]}
                data-flx="app.skeleton.sidebar-shell-skeleton.content">
                <GuildChannelListSkeleton />
                <flx-app-guild-sidebar-skeleton-bottom-spacer className={cx![FLX, styles::bottomSpacer]}
                    data-flx="app.skeleton.guild-sidebar-skeleton.bottom-spacer" />
            </flx-app-sidebar-shell-skeleton-content>
        </flx-app-sidebar-shell-skeleton>
    }
}
