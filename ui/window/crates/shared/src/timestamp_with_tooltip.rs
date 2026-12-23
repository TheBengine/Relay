// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/TimestampWithTooltip.tsx

use css::TimestampWithTooltip as styles;
use state::user::date_formatting::get_formatted_date_time_with_seconds;
use ui_base::tooltip::{Tooltip, TooltipMaxWidth};
use view::prelude::*;

/// `date` in milliseconds.
#[component]
pub fn TimestampWithTooltip(
    date: f64,
    class_name: Option<Str>,
    container_ref: Option<Callback<Option<web::Element>>>,
    copy_hidden: bool,
    children: Node,
) -> Node {
    let formatted = get_formatted_date_time_with_seconds(date);
    let iso = js_sys::Date::new(&date.into()).to_iso_string();
    jsx! {
        <span
            ref={container_ref}
            className={cx![class_name, styles::container]}
            data-message-copy-hidden={copy_hidden.then_some("true")}
            data-flx="channel.timestamp-with-tooltip.container"
        >
            <Tooltip delay={750} text={formatted.clone()} maxWidth={TooltipMaxWidth::None}>
                <time
                    dateTime={String::from(iso)}
                    data-full-date-time={formatted}
                    data-flx="channel.timestamp-with-tooltip.render-time-element.time"
                >
                    <i className={styles::hiddenSpacer} aria-hidden="true" data-flx="channel.timestamp-with-tooltip.hidden-spacer">
                        {" "}
                    </i>
                    {children}
                </time>
            </Tooltip>
        </span>
    }
}
