// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/skeleton/{GuildSidebarSkeleton,SidebarShellSkeleton,SkeletonBlock,SkeletonSeed}.tsx
// Without SkeletonLayoutMemory: every community waits with the shape the source shows for one never seen.

use css::{GuildSidebarSkeleton as styles, SidebarShellSkeleton as shell, Skeleton as skeleton};
use shared::controls::FLX;
use view::prelude::*;

const FALLBACK_CATEGORY_CHANNEL_COUNTS: [usize; 4] = [3, 5, 4, 6];

fn hash_string(text: &str) -> u32 {
    text.encode_utf16().fold(2_166_136_261, |hash: u32, unit| (hash ^ u32::from(unit)).wrapping_mul(16_777_619))
}

/// `createSkeletonRandomFromKey`: the same row of numbers every time.
fn skeleton_random(key: &str) -> impl FnMut() -> f64 {
    let mut state = match hash_string(key) {
        0 => 0x9e37_79b9,
        seed => seed,
    };
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / 4_294_967_296.0
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Block,
    Line,
}

/// `SkeletonBlock` and `SkeletonLine`
#[component]
fn Bone(shape: Shape, width: Str, height: &'static str, muted: bool, strong: bool, class_name: Option<Str>) -> Node {
    let radius = if shape == Shape::Line { skeleton::radiusPill } else { skeleton::radiusSm };
    let class_name = cx![
        FLX,
        skeleton::skeleton,
        radius,
        (muted, skeleton::emphasisMuted),
        (strong, skeleton::emphasisStrong),
        class_name,
    ];
    let size = style! { "--skeleton-width" => width, "--skeleton-height" => height };
    match shape {
        Shape::Block => jsx! {
            <flx-skeleton-block className={class_name} style={size} data-flx="app.skeleton.skeleton-block.flx-skeleton-block" />
        },
        Shape::Line => jsx! {
            <flx-skeleton-line className={class_name} style={size} data-flx="app.skeleton.skeleton-line.flx-skeleton-line" />
        },
    }
}

fn channel_row(key: usize, width: f64) -> Node {
    jsx! {
        <flx-app-guild-sidebar-skeleton-channel key={key} className={cx![FLX, styles::row, styles::rowChannel]}
            data-flx="app.skeleton.guild-sidebar-skeleton.guild-channel-skeleton-row.row">
            <Bone shape={Shape::Block} width="1.25rem" height="1.25rem" muted className={styles::channelIcon} />
            <Bone shape={Shape::Line} width={format!("{width}%")} height="0.75rem" />
        </flx-app-guild-sidebar-skeleton-channel>
    }
}

fn category_group(key: usize, label_width: f64, channels: Vec<f64>) -> Node {
    jsx! {
        <flx-app-guild-sidebar-skeleton-group key={key} className={cx![FLX, styles::group]}
            data-flx="app.skeleton.guild-sidebar-skeleton.guild-category-skeleton-group.group">
            <flx-app-guild-sidebar-skeleton-category className={cx![FLX, styles::row, styles::rowCategory]}
                data-flx="app.skeleton.guild-sidebar-skeleton.guild-category-skeleton-group.row">
                <Bone shape={Shape::Line} width={format!("{label_width}%")} height="0.625rem" muted />
                <Bone shape={Shape::Block} width="0.75rem" height="0.75rem" muted className={styles::categoryCaret} />
            </flx-app-guild-sidebar-skeleton-category>
            {channels.into_iter().enumerate().map(|(key, width)| channel_row(key, width)).collect::<Vec<_>>()}
        </flx-app-guild-sidebar-skeleton-group>
    }
}

/// Communities as they may look: five or so rows below each of a few headings.
#[component]
pub fn GuildChannelListSkeleton() -> Node {
    let mut random = skeleton_random("guild-sidebar-skeleton-channels");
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
                    <Bone shape={Shape::Line} width="55%" height="0.75rem" strong />
                    <Bone shape={Shape::Block} width="1rem" height="1rem" muted className={shell::headerCaret} />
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
