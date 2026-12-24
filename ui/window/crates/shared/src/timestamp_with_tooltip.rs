// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/TimestampWithTooltip.tsx

use css::TimestampWithTooltip as styles;
use state::user::date_formatting::get_formatted_date_time_with_seconds;
use ui::{Tooltip, TooltipMaxWidth};
use view::prelude::*;

/// A time as it is shown; the whole date and time stand beside it on a longer hover.
#[component]
pub fn TimestampWithTooltip(
    date: f64,
    children: Node,
    class_name: Option<Str>,
    container_ref: Option<Ref<Option<HtmlElement>>>,
    /// Left out when the message is copied from the page.
    copy_hidden: bool,
) -> Node {
    let formatted: Str = get_formatted_date_time_with_seconds(date);
    let iso = String::from(js_sys::Date::new(&date.into()).to_iso_string());
    let time = jsx! {
        <time dateTime={iso} data-full-date-time={&formatted} data-flx="channel.timestamp-with-tooltip.render-time-element.time">
            <i className={styles::hiddenSpacer} aria-hidden="true" data-flx="channel.timestamp-with-tooltip.hidden-spacer">" "</i>
            {children}
        </time>
    };
    let own = use_ref(|| None::<HtmlElement>);
    jsx! {
        <span ref={container_ref.unwrap_or(own)} className={cx![class_name, styles::container]}
            data-message-copy-hidden={copy_hidden.then_some("true")} data-flx="channel.timestamp-with-tooltip.container">
            <Tooltip delay={750} text={formatted} maxWidth={TooltipMaxWidth::None}>{time}</Tooltip>
        </span>
    }
}
