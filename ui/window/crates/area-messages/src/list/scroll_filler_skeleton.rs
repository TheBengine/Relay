// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/skeleton/ScrollFillerSkeleton.tsx

use super::placeholder_specs::{PlaceholderMessageGroup, PlaceholderSpecs};
use css::ScrollFillerSkeleton as styles;
use shared::controls::FLX;
use shared::skeleton::{block, circle, line, Emphasis};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const TALL: &str = "0.75rem";
const LOW: &str = "0.625rem";

fn percent(width: f64) -> Str {
    format!("{width}%").into()
}

fn attachment((width, height): (f64, f64)) -> Node {
    block(rem_from_px(width), rem_from_px(height), css::Skeleton::radiusLg, "")
}

fn cozy_group(key: usize, group: &PlaceholderMessageGroup, margin: Style) -> Node {
    let first = group.line_widths.first().copied().unwrap_or_default();
    jsx! {
        <flx-message-list-skeleton-group key={key} className={cx![FLX, styles::messageGroup]} style={margin}
            data-flx="app.skeleton.scroll-filler-skeleton.cozy-scroll-filler-skeleton-group.message-group">
            <flx-message-list-skeleton-group-row className={cx![FLX, styles::group]}
                data-flx="app.skeleton.scroll-filler-skeleton.cozy-scroll-filler-skeleton-group.group">
                {circle("var(--message-avatar-size)", styles::avatar)}
                <flx-message-list-skeleton-body className={cx![FLX, styles::body]}
                    data-flx="app.skeleton.scroll-filler-skeleton.cozy-scroll-filler-skeleton-group.body">
                    <flx-message-list-skeleton-header className={cx![FLX, styles::header]}
                        data-flx="app.skeleton.scroll-filler-skeleton.cozy-scroll-filler-skeleton-group.header">
                        {line(percent(group.username_width), TALL, Emphasis::Strong, "")}
                        {line(percent(group.timestamp_width), LOW, Emphasis::Muted, "")}
                    </flx-message-list-skeleton-header>
                    <flx-message-list-skeleton-lead-line className={cx![FLX, styles::cozyLeadLine]}
                        data-flx="app.skeleton.scroll-filler-skeleton.cozy-scroll-filler-skeleton-group.cozy-lead-line">
                        {line(percent(first), TALL, Emphasis::Default, "")}
                    </flx-message-list-skeleton-lead-line>
                </flx-message-list-skeleton-body>
            </flx-message-list-skeleton-group-row>
            {group.line_widths.iter().enumerate().skip(1).map(|(index, width)| jsx! {
                <flx-message-list-skeleton-cozy-continuation key={index} className={cx![FLX, styles::cozyContinuation]}
                    data-flx="app.skeleton.scroll-filler-skeleton.cozy-scroll-filler-skeleton-group.cozy-continuation">
                    {line(percent(*width), TALL, Emphasis::Default, styles::cozyContinuationLine)}
                </flx-message-list-skeleton-cozy-continuation>
            }).collect::<Vec<_>>()}
            {group.attachment.map(|size| jsx! {
                <flx-message-list-skeleton-cozy-attachment className={cx![FLX, styles::cozyAttachment]}
                    data-flx="app.skeleton.scroll-filler-skeleton.cozy-scroll-filler-skeleton-group.cozy-attachment">
                    {attachment(size)}
                </flx-message-list-skeleton-cozy-attachment>
            })}
        </flx-message-list-skeleton-group>
    }
}

fn compact_group(key: usize, group: &PlaceholderMessageGroup, margin: Style, avatars_visible: bool) -> Node {
    let author = || {
        let username = line(percent((group.username_width * 0.45).min(32.0)), TALL, Emphasis::Strong, styles::compactUsername);
        if !avatars_visible {
            return username;
        }
        jsx! {
            <flx-message-list-skeleton-compact-author className={cx![FLX, styles::compactAuthorPrefix]}
                data-flx="app.skeleton.scroll-filler-skeleton.compact-scroll-filler-skeleton-group.compact-author-prefix">
                {circle("var(--message-avatar-size-compact)", styles::compactAvatar)}
                {username}
            </flx-message-list-skeleton-compact-author>
        }
    };
    jsx! {
        <flx-message-list-skeleton-group key={key} className={cx![FLX, styles::messageGroup]} style={margin}
            data-flx="app.skeleton.scroll-filler-skeleton.compact-scroll-filler-skeleton-group.message-group">
            <flx-message-list-skeleton-compact-messages className={cx![FLX, styles::compactMessages]}
                data-flx="app.skeleton.scroll-filler-skeleton.compact-scroll-filler-skeleton-group.compact-messages">
                {group.line_widths.iter().enumerate().map(|(index, width)| jsx! {
                    <flx-message-list-skeleton-compact-row key={index} className={cx![FLX, styles::compactRow]}
                        data-flx="app.skeleton.scroll-filler-skeleton.compact-scroll-filler-skeleton-group.compact-row">
                        <flx-message-list-skeleton-compact-timestamp className={cx![FLX, styles::compactTimestamp]}
                            data-flx="app.skeleton.scroll-filler-skeleton.compact-scroll-filler-skeleton-group.compact-timestamp">
                            {line(percent((55.0 + group.timestamp_width).min(78.0)), LOW, Emphasis::Muted, "")}
                        </flx-message-list-skeleton-compact-timestamp>
                        <flx-message-list-skeleton-compact-body className={cx![FLX, styles::compactBody]}
                            data-flx="app.skeleton.scroll-filler-skeleton.compact-scroll-filler-skeleton-group.compact-body">
                            {(index == 0).then(author)}
                            {line(percent(*width), TALL, Emphasis::Default, styles::compactLine)}
                        </flx-message-list-skeleton-compact-body>
                    </flx-message-list-skeleton-compact-row>
                }).collect::<Vec<_>>()}
            </flx-message-list-skeleton-compact-messages>
            {group.attachment.map(|size| jsx! {
                <flx-message-list-skeleton-compact-attachment className={cx![FLX, styles::compactAttachment]}
                    data-flx="app.skeleton.scroll-filler-skeleton.compact-scroll-filler-skeleton-group.compact-attachment">
                    {attachment(size)}
                </flx-message-list-skeleton-compact-attachment>
            })}
        </flx-message-list-skeleton-group>
    }
}

/// Grey messages in the place of those not loaded.
#[component]
pub fn ScrollFillerSkeleton(specs: PlaceholderSpecs) -> Node {
    let PlaceholderSpecs { compact, compact_avatars_visible, groups, total_height, group_spacing } = specs;
    let margin = |index: usize| {
        let margin = if index + 1 == groups.len() { "0".into() } else { rem_from_px(group_spacing) };
        style! { "margin-bottom" => margin }
    };
    jsx! {
        <flx-message-list-skeleton className={cx![FLX, styles::wrapper, (compact, styles::wrapperCompact)]}
            style={style! { "height" => rem_from_px(total_height) }} data-flx="app.skeleton.scroll-filler-skeleton.wrapper">
            {groups.iter().enumerate().map(|(index, group)| if compact {
                compact_group(index, group, margin(index), compact_avatars_visible)
            } else {
                cozy_group(index, group, margin(index))
            }).collect::<Vec<_>>()}
        </flx-message-list-skeleton>
    }
}
