// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelDivider.tsx

use base::tr;
use css::ChannelDivider as styles;
use view::prelude::*;

/// `Divider`: the line of a day, of the unread, or of both.
#[component]
pub fn ChannelDivider(
    red: bool,
    children: Node,
    #[default(8.0)] spacing: f64,
    is_date: bool,
    style: Option<Style>,
    class_name: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let own = style.unwrap_or_default();
    let spaced = style! { "margin-top" => px(spacing), "margin-bottom" => px(spacing) }.merge(own.clone());
    let has_children = !children.is_empty() && !children.text().is_empty();
    if red && is_date && has_children {
        return jsx! {
            <div className={cx![styles::unreadContainer, styles::unreadDate, class_name]} style={spaced}
                data-flx="channel.divider.unread-container" {..rest}>
                <div className={styles::unreadLine} data-flx="channel.divider.unread-line" />
                <span className={styles::dateWithUnreadText} data-flx="channel.divider.date-with-unread-text">{children}</span>
                <div className={styles::unreadLine} data-flx="channel.divider.unread-line--2" />
                <span className={styles::unreadBadge} data-flx="channel.divider.unread-badge"><ui::Trans>{tr!("New")}</ui::Trans></span>
            </div>
        };
    }
    if red {
        return jsx! {
            <div className={cx![styles::unreadContainer, class_name]} style={own}
                data-flx="channel.divider.unread-container--2" {..rest}>
                <div className={styles::unreadLine} data-flx="channel.divider.unread-line--3" />
                <span className={styles::unreadBadge} data-flx="channel.divider.unread-badge--2">
                    {if has_children { children } else { jsx!(<ui::Trans>{tr!("New")}</ui::Trans>) }}
                </span>
            </div>
        };
    }
    jsx! {
        <div className={cx![styles::container, class_name]} style={spaced} data-flx="channel.divider.container" {..rest}>
            <div className={styles::line} data-flx="channel.divider.line" />
            {has_children.then(|| jsx! {
                <span className={cx![styles::text, "text"]} data-flx="channel.divider.text">{children}</span>
            })}
            <div className={styles::line} data-flx="channel.divider.line--2" />
        </div>
    }
}
