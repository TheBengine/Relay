// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MemberListSkeleton.tsx (without what the last start remembered)

use super::member_list_metrics::member_list_metrics_style;
use base::numbers::plain;
use css::MemberListSkeleton as styles;
use css::Skeleton as skeleton;
use shared::controls::FLX;
use view::prelude::*;

/// Width of the heading, number of rows.
const GUILD_GROUPS: [(&str, u32); 3] = [("5rem", 7), ("6.25rem", 9), ("4.5rem", 8)];

/// features/app/components/skeleton/SkeletonSeed.ts, createSkeletonRandomFromKey
fn skeleton_random_from_key(key: &str) -> impl FnMut() -> f64 {
    let hash = key.encode_utf16().fold(2_166_136_261u32, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(16_777_619));
    let mut state = if hash == 0 { 0x9e37_79b9 } else { hash };
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / 4_294_967_296.0
    }
}

/// Width of the name and of the status, in percent.
fn row_spec(row_index: u32) -> (f64, f64) {
    let mut random = skeleton_random_from_key(&format!("member-list-skeleton|guild|{row_index}"));
    (40.0 + random() * 40.0, 30.0 + random() * 50.0)
}

/// features/app/components/skeleton/SkeletonLine.tsx
fn skeleton_line(width: Str, height: &'static str, muted: bool) -> Node {
    jsx! {
        <flx-skeleton-line className={cx![FLX, skeleton::skeleton, skeleton::radiusPill, (muted, skeleton::emphasisMuted)]}
            style={style! { "--skeleton-width" => width, "--skeleton-height" => height }}
            data-flx="app.skeleton.skeleton-line.flx-skeleton-line" />
    }
}

/// A row that is not here yet.
#[component]
pub fn MemberListSkeletonRow(index: u32) -> Node {
    let (name_width, status_width) = row_spec(index);
    let percent = |width: f64| Str::from(format!("{}%", plain(width)));
    jsx! {
        <flx-channel-member-skeleton className={cx![FLX, styles::row]} style={member_list_metrics_style()}
            data-flx="channel.member-list-skeleton.member-list-skeleton-row-shape.row">
            <flx-channel-member-skeleton-content className={cx![FLX, styles::rowContent]}
                data-flx="channel.member-list-skeleton.member-list-skeleton-row-shape.row-content">
                <flx-skeleton-circle className={cx![FLX, skeleton::skeleton, skeleton::radiusCircle]}
                    style={style! { "--skeleton-width" => "2rem", "--skeleton-height" => "2rem" }}
                    data-flx="app.skeleton.skeleton-circle.flx-skeleton-circle" />
                <flx-channel-member-skeleton-info className={cx![FLX, styles::rowInfo]}
                    data-flx="channel.member-list-skeleton.member-list-skeleton-row-shape.row-info">
                    <flx-channel-member-skeleton-name className={cx![FLX, styles::nameSlot]}
                        data-flx="channel.member-list-skeleton.member-list-skeleton-row-shape.name-slot">
                        {skeleton_line(percent(name_width), "0.625rem", false)}
                    </flx-channel-member-skeleton-name>
                    <flx-channel-member-skeleton-status className={cx![FLX, styles::statusSlot]}
                        data-flx="channel.member-list-skeleton.member-list-skeleton-row-shape.status-slot">
                        {skeleton_line(percent(status_width), "0.5rem", true)}
                    </flx-channel-member-skeleton-status>
                </flx-channel-member-skeleton-info>
            </flx-channel-member-skeleton-content>
        </flx-channel-member-skeleton>
    }
}

/// The whole list of a community while it loads.
#[component]
pub fn MemberListSkeleton() -> Node {
    let mut row_index = 0;
    let groups = GUILD_GROUPS.iter().enumerate().map(|(index, (heading_width, row_count))| {
        let first = row_index;
        row_index += row_count;
        let rows = (first..row_index).map(|index| jsx! { <MemberListSkeletonRow key={index} index={index} /> });
        jsx! {
            <flx-channel-member-skeleton-group key={format!("{index}-{heading_width}")} className={cx![FLX, styles::group]}
                data-flx="channel.member-list-skeleton.group">
                <flx-channel-member-skeleton-group-header className={cx![FLX, styles::groupHeader]}
                    data-flx="channel.member-list-skeleton.group-header">
                    {skeleton_line((*heading_width).into(), "0.625rem", true)}
                </flx-channel-member-skeleton-group-header>
                <flx-channel-member-skeleton-group-rows className={cx![FLX, styles::rows]} data-flx="channel.member-list-skeleton.rows">
                    {rows.collect::<Vec<_>>()}
                </flx-channel-member-skeleton-group-rows>
            </flx-channel-member-skeleton-group>
        }
    });
    let groups = groups.collect::<Vec<_>>();
    jsx! {
        <flx-channel-member-list-skeleton className={cx![FLX, styles::groups]} style={member_list_metrics_style()}
            aria-hidden={true} data-flx="channel.member-list-skeleton.groups">
            {groups}
        </flx-channel-member-list-skeleton>
    }
}

#[cfg(test)]
mod tests {
    use super::row_spec;

    #[test]
    fn rows_stay_as_wide_as_they_were() {
        assert_eq!(row_spec(3), row_spec(3));
        assert!((0..30).map(row_spec).all(|(name, status)| (40.0..80.0).contains(&name) && (30.0..80.0).contains(&status)));
    }
}
