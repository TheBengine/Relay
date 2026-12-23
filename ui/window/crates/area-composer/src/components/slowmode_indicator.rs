// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/SlowmodeIndicator.tsx

use base::time::local_number;
use base::tr;
use css::SlowmodeIndicator as styles;
use icons::ClockIcon;
use state::user::locale_utils::get_formatting_locale;
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const SECONDS_PER_MINUTE: f64 = 60.0;
const SECONDS_PER_HOUR: f64 = 3600.0;
const SECONDS_PER_DAY: f64 = 86400.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LabelMode {
    Full,
    Compact,
    Icon,
}

fn width_of(element: &HtmlElement) -> f64 {
    element.get_bounding_client_rect().width()
}

fn format_duration_part(value: f64, unit: &str, locale: &str) -> String {
    local_number(value, locale, &format!(r#"{{"style":"unit","unit":"{unit}","unitDisplay":"short"}}"#))
}

fn format_time_segment(value: f64, locale: &str) -> String {
    local_number(value, locale, r#"{"minimumIntegerDigits":2,"useGrouping":false}"#)
}

/// `hh:mm:ss`, without the hours when there are none.
pub fn format_slowmode_time(ms: f64, locale: &str) -> String {
    let total = (ms / 1000.0).ceil();
    let hours = (total / SECONDS_PER_HOUR).floor();
    let minutes = ((total % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE).floor();
    let short = format!("{}:{}", format_time_segment(minutes, locale), format_time_segment(total % 60.0, locale));
    if hours > 0.0 { format!("{}:{short}", format_time_segment(hours, locale)) } else { short }
}

fn format_slowmode_duration(ms: f64, locale: &str) -> String {
    let total = (ms / 1000.0).round().max(1.0);
    let with_rest = |whole: f64, unit: &str, rest: f64, rest_unit: &str| {
        let part = format_duration_part(whole, unit, locale);
        if rest == 0.0 { part } else { format!("{part} {}", format_duration_part(rest, rest_unit, locale)) }
    };
    if total < SECONDS_PER_MINUTE {
        format_duration_part(total, "second", locale)
    } else if total < SECONDS_PER_HOUR {
        with_rest((total / SECONDS_PER_MINUTE).floor(), "minute", total % SECONDS_PER_MINUTE, "second")
    } else if total < SECONDS_PER_DAY {
        let minutes = ((total % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE).round();
        with_rest((total / SECONDS_PER_HOUR).floor(), "hour", minutes, "minute")
    } else {
        format_duration_part((total / SECONDS_PER_DAY).round(), "day", locale)
    }
}

/// Both in milliseconds.
#[component]
pub fn SlowmodeIndicator(slowmode_remaining: f64, slowmode_duration: f64, is_immune: bool) -> Node {
    let locale = get_formatting_locale();
    let on_cooldown = !is_immune && slowmode_remaining > 0.0;
    let duration = format_slowmode_duration(slowmode_duration, &locale);
    let tooltip = if is_immune {
        tr!("Slowmode is set to {durationLabel}, but you are immune.", durationLabel = &duration)
    } else if on_cooldown {
        tr!("Slowmode is set to {durationLabel}. Wait before sending another message.", durationLabel = &duration)
    } else {
        tr!("Slowmode is set to {durationLabel} for this channel.", durationLabel = &duration)
    };
    let time = on_cooldown.then(|| format_slowmode_time(slowmode_remaining, &locale));
    let status_label = match &time {
        Some(remaining) => tr!("Slowmode is active ({remaining})", remaining),
        None => tr!("Slowmode is enabled"),
    };
    let compact_label = Str::from(time.unwrap_or(duration));
    let container = use_ref(|| None::<HtmlElement>);
    let full_measure = use_ref(|| None::<HtmlElement>);
    let compact_measure = use_ref(|| None::<HtmlElement>);
    let full_width_probe = use_ref(|| None::<HtmlElement>);
    let max_width_probe = use_ref(|| None::<HtmlElement>);
    let label_mode = use_state(|| LabelMode::Full);
    use_layout_effect((status_label.clone(), compact_label.clone()), move || {
        let (container, full, compact) = (container.get()?, full_measure.get()?, compact_measure.get()?);
        let (full_width, max_width) = (full_width_probe.get()?, max_width_probe.get()?);
        let icon = container.get_elements_by_class_name(styles::icon).item(0)?;
        let evaluate = with!((full, compact, full_width, max_width) move || {
            let style = dom::window().get_computed_style(&container).ok().flatten();
            let gap = style.and_then(|style| style.get_property_value("column-gap").ok());
            let gap = gap.map(|gap| view::js_sys::parse_float(&gap)).filter(|gap| !gap.is_nan()).unwrap_or(0.0);
            let icon_width = icon.get_bounding_client_rect().width() + gap;
            label_mode.set(if icon_width + width_of(&full) <= width_of(&full_width) {
                LabelMode::Full
            } else if icon_width + width_of(&compact) <= width_of(&max_width) {
                LabelMode::Compact
            } else {
                LabelMode::Icon
            });
        });
        evaluate();
        let watched = [full.as_ref(), compact.as_ref(), full_width.as_ref(), max_width.as_ref()];
        Some(ResizeWatch::new(&watched, move |_| evaluate()))
    });
    let label = match label_mode.get() {
        LabelMode::Full => jsx! { <span className={styles::label} data-flx="channel.slowmode-indicator.label">{status_label.clone()}</span> },
        mode => jsx! {
            <>
                <span className={styles::srOnly} data-flx="channel.slowmode-indicator.accessible-label">{status_label.clone()}</span>
                {(mode == LabelMode::Compact).then(|| jsx! {
                    <span aria-hidden="true" className={styles::label} data-flx="channel.slowmode-indicator.compact-label">
                        {compact_label.clone()}
                    </span>
                })}
            </>
        },
    };
    let measured = cx![styles::label, styles::measure];
    jsx! {
        <Tooltip text={tooltip}>
            <div ref={container} className={cx![styles::container, on_cooldown.then_some(styles::cooldown)]}
                data-flx="channel.slowmode-indicator.container">
                <ClockIcon size={rem_from_px(12)} weight="fill" className={styles::icon} data-flx="channel.slowmode-indicator.clock-icon" />
                {label}
                <span aria-hidden="true" className={styles::measureClip} data-flx="channel.slowmode-indicator.measure-clip">
                    <span ref={full_measure} className={measured.clone()} data-flx="channel.slowmode-indicator.full-measure">{status_label}</span>
                    <span ref={compact_measure} className={measured} data-flx="channel.slowmode-indicator.compact-measure">{compact_label}</span>
                    <span ref={full_width_probe} className={styles::fullWidthProbe} data-flx="channel.slowmode-indicator.full-width-probe" />
                    <span ref={max_width_probe} className={styles::maxWidthProbe} data-flx="channel.slowmode-indicator.max-width-probe" />
                </span>
            </div>
        </Tooltip>
    }
}
