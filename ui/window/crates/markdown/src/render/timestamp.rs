// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/TimestampRenderer.tsx

use crate::lookup::lookup;
use crate::pending::{keep_ticking, now_second};
use crate::text::{date_from_unix_seconds, date_time_with_seconds, format_timestamp, relative_to_now};
use css::{Markup as styles, TimestampRenderer};
use markdown_ast::TimestampStyle;
use ui_base::tooltip::{Tooltip, TooltipMaxWidth, TooltipPosition};
use view::prelude::*;

#[component]
pub(super) fn Timestamp(timestamp: u64, style: TimestampStyle) -> Node {
    let ticks = style == TimestampStyle::RelativeTime;
    use_effect(ticks, move || ticks.then(keep_ticking));
    let (shown, relative) = use_computed((timestamp, style), move || {
        if ticks {
            now_second();
        }
        match date_from_unix_seconds(timestamp) {
            Some(at) => (format_timestamp(timestamp, style), relative_to_now(at, &lookup().settings().locale)),
            None => Default::default(),
        }
    });
    let Some(at) = date_from_unix_seconds(timestamp) else {
        return jsx! { <span className={styles::timestamp}>{timestamp.to_string()}</span> };
    };
    let full = date_time_with_seconds(at);
    let text = Callback::new(move |()| {
        jsx! {
            <div className={TimestampRenderer::tooltipContainer} data-flx="messaging.markdown.renderers.timestamp-renderer.div">
                <div
                    className={TimestampRenderer::tooltipFullDateTime}
                    data-flx="messaging.markdown.renderers.timestamp-renderer.div--2"
                >
                    {&full}
                </div>
                <div
                    className={TimestampRenderer::tooltipRelativeTime}
                    data-flx="messaging.markdown.renderers.timestamp-renderer.div--3"
                >
                    {&relative}
                </div>
            </div>
        }
    });
    let iso = js_sys::Date::new(&at.into()).to_iso_string();
    jsx! {
        <Tooltip text={text} position={TooltipPosition::Top} delay={200} maxWidth={TooltipMaxWidth::Xl}>
            <time
                className={styles::timestamp}
                dateTime={String::from(iso)}
                data-flx="messaging.markdown.renderers.timestamp-renderer.time"
            >
                {shown}
            </time>
        </Tooltip>
    }
}
