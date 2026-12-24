// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MemberListSkeleton.tsx (without what the last start remembered)

use super::member_list_metrics::member_list_metrics_style;
use base::numbers::plain;
use css::MemberListSkeleton as styles;
use shared::controls::FLX;
use shared::skeleton::{circle, line, random_from_key, Emphasis};
use view::prelude::*;

/// Width of the heading, number of rows.
const GUILD_GROUPS: [(&str, u32); 3] = [("5rem", 7), ("6.25rem", 9), ("4.5rem", 8)];

/// Width of the name and of the status, in percent.
fn row_spec(row_index: u32) -> (f64, f64) {
    let mut random = random_from_key(&format!("member-list-skeleton|guild|{row_index}"));
    (40.0 + random() * 40.0, 30.0 + random() * 50.0)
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
                {circle("2rem", "")}
                <flx-channel-member-skeleton-info className={cx![FLX, styles::rowInfo]}
                    data-flx="channel.member-list-skeleton.member-list-skeleton-row-shape.row-info">
                    <flx-channel-member-skeleton-name className={cx![FLX, styles::nameSlot]}
                        data-flx="channel.member-list-skeleton.member-list-skeleton-row-shape.name-slot">
                        {line(percent(name_width), "0.625rem", Emphasis::Default, "")}
                    </flx-channel-member-skeleton-name>
                    <flx-channel-member-skeleton-status className={cx![FLX, styles::statusSlot]}
                        data-flx="channel.member-list-skeleton.member-list-skeleton-row-shape.status-slot">
                        {line(percent(status_width), "0.5rem", Emphasis::Muted, "")}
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
                    {line(*heading_width, "0.625rem", Emphasis::Muted, "")}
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
