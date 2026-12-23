// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Slider.tsx

use super::base_slider::{focus, use_base_slider, BaseSlider, Options, Reason};
use super::slider_math::{
    build_marker_state, clamp, scale_value_equidistant, snap_value_to_marker, unscale_value_equidistant,
};
use super::slider_reset_controls::{ResetButtonPlacement, SliderResetControls};
use super::slider_tooltip_portal::SliderTooltipPortal;
use base::tr;
use css::Slider as styles;
use ui_base::state::keyboard_mode;
use view::prelude::*;
use view::Attr;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MarkerPosition {
    #[default]
    Above,
    Below,
}

fn tell_page(kind: &str) {
    if let Ok(event) = web::CustomEvent::new(kind) {
        let _ = dom::document().dispatch_event(&event);
    }
}

fn styled(attrs: Attrs, more: Style) -> Attrs {
    let own = match attrs.get("style") {
        Some(Attr::Style(style)) => style.clone(),
        _ => Style::new(),
    };
    attrs.set("style", own.merge(more))
}

/// With `value` it is controlled, else it starts at `default_value`. `as_value_changes` hears every
/// change and `on_value_change` then only the last. `ref` is told the outermost `<div>`.
#[component]
pub fn Slider(
    #[default(10.0)] default_value: f64,
    factory_default_value: Option<f64>,
    #[default(0.0)] min_value: f64,
    #[default(100.0)] max_value: f64,
    disabled: bool,
    equidistant: bool,
    #[default(Vec::new())] markers: Vec<f64>,
    class_name: Option<Str>,
    aria_label: Option<Str>,
    aria_labelled_by: Option<Str>,
    aria_value_text: Option<Str>,
    stick_to_markers: bool,
    mini: bool,
    #[default(MarkerPosition::Above)] marker_position: MarkerPosition,
    vertical: bool,
    on_value_change: Option<Callback<f64>>,
    on_value_render: Option<Callback<f64, Node>>,
    on_marker_render: Option<Callback<f64, Node>>,
    as_value_changes: Option<Callback<f64>>,
    on_pointer_interaction_change: Option<Callback<bool>>,
    stop_event_propagation: bool,
    #[default(Style::new())] bar_styles: Style,
    #[default(Style::new())] fill_styles: Style,
    children: Node,
    value: Option<f64>,
    step: Option<f64>,
    show_reset_button: bool,
    on_reset: Option<Callback>,
    reset_tooltip: Option<Str>,
    #[default(ResetButtonPlacement::Inline)] reset_button_placement: ResetButtonPlacement,
    reset_label: Node,
    reset_accessory: Node,
    #[rest] rest: Attrs,
) -> Node {
    let controlled = value;
    let thumb = use_ref(|| None::<HtmlElement>);
    let is_held = use_ref(|| false);
    let uncontrolled = use_state(|| default_value);
    let show_tooltip = use_state(|| false);
    let is_interacting = use_state(|| false);

    let marks = build_marker_state(&markers, min_value, max_value, equidistant);
    let base_min = marks.min;
    let base_max = if marks.max > marks.min { marks.max } else { marks.min + 1.0 };
    let step = step.unwrap_or_else(|| ((base_max - base_min) / 100.0).max(f64::EPSILON));
    let normalize = with!((marks) move |next: f64| {
        let next = clamp(next, marks.min, marks.max);
        if stick_to_markers { snap_value_to_marker(next, &marks) } else { next }
    });
    let value = normalize(controlled.unwrap_or_else(|| uncontrolled.get()));
    let is_scaled = equidistant && marks.sorted_markers.len() > 1;
    let visual_percent = is_scaled.then(|| Str::from(format!("{}%", scale_value_equidistant(&marks.sorted_markers, value))));
    let resolve = with!((marks, normalize) move |next: f64, reason: Reason| {
        if !is_scaled || !matches!(reason, Reason::TrackPress | Reason::Drag) {
            return normalize(next);
        }
        let percent = (next - base_min) / (base_max - base_min) * 100.0;
        normalize(unscale_value_equidistant(&marks.sorted_markers, percent))
    });

    let end_interaction = use_latest(with!((on_pointer_interaction_change) move |()| {
        if !is_held.replace(false) {
            return;
        }
        is_interacting.set(false);
        show_tooltip.set(false);
        if let Some(tell) = &on_pointer_interaction_change {
            tell.call(false);
        }
        tell_page("slider-drag-end");
    }));
    let begin_interaction = move || {
        if is_held.replace(true) {
            return;
        }
        is_interacting.set(true);
        show_tooltip.set(true);
        if let Some(tell) = &on_pointer_interaction_change {
            tell.call(true);
        }
        tell_page("slider-drag-start");
    };
    let changed = with!((resolve, as_value_changes, on_value_change) move |(next, reason): (f64, Reason)| {
        let next = resolve(next, reason);
        if controlled.is_none() {
            uncontrolled.set(next);
        }
        if let Some(tell) = as_value_changes.as_ref().or(on_value_change.as_ref()) {
            tell.call(next);
        }
    });
    let committed = with!((on_value_change, end_interaction) move |(next, reason): (f64, Reason)| {
        if let Some(tell) = on_value_change.as_ref().filter(|_| as_value_changes.is_some()) {
            tell.call(resolve(next, reason));
        }
        end_interaction.run();
    });
    let BaseSlider { root, control, track, indicator, thumb: thumb_attrs, input, input_element } = use_base_slider(Options {
        value,
        min: base_min,
        max: base_max,
        step,
        large_step: step * 10.0,
        vertical,
        disabled,
        on_value_change: Callback::new(changed),
        on_value_committed: Callback::new(committed),
    });

    let reset = with!((normalize, on_value_change) move || {
        let Some(factory_default) = factory_default_value.filter(|_| !disabled) else { return };
        let reset_value = normalize(factory_default);
        if let Some(on_reset) = &on_reset {
            on_reset.run();
        } else {
            uncontrolled.set(reset_value);
            if let Some(tell) = &on_value_change {
                tell.call(reset_value);
            }
        }
        if let Some(input) = input_element.get() {
            focus(&input, None);
        }
    });
    use_effect(default_value, move || uncontrolled.set(default_value));
    use_effect(is_interacting.get(), with!((end_interaction) move || {
        is_interacting.get().then(|| {
            let end = |on: &web::EventTarget, kind: &'static str, how: view::Listen| {
                let end = end_interaction.clone();
                Listener::with(on, kind, how, move |_: web::Event| end.run())
            };
            let document = dom::document();
            vec![
                end(&document, "pointerup", view::Listen::CAPTURE),
                end(&document, "pointercancel", view::Listen::CAPTURE),
                end(&dom::window(), "blur", view::Listen::default()),
            ]
        })
    }));
    use_effect(disabled, move || {
        if disabled {
            end_interaction.run();
        }
    });

    let maybe_stop = move |e: AnyEvent| {
        if stop_event_propagation {
            e.stop_propagation();
        }
    };
    let hide_unless_held = move || {
        if !is_held.get() {
            show_tooltip.set(false);
        }
    };
    let has_marks = !marks.marker_positions.is_empty();
    let last = marks.marker_positions.len().saturating_sub(1);
    let marker = |(place, (&at, &position)): (usize, (&f64, &f64))| {
        let shown = on_marker_render.as_ref().map_or_else(|| at.into_node(), |render| render.call(at));
        let class = cx![
            styles::mark,
            (place == 0, styles::markEndpointStart),
            (place == last && place != 0, styles::markEndpointEnd),
            (Some(at) == factory_default_value, styles::defaultValue),
        ];
        let has_dash = !shown.is_empty();
        jsx! {
            <div key={format!("{at}-{place}")} className={class} style={style! { "inset-inline-start" => format!("{position}%") }} data-flx="ui.slider.mark">
                <div className={styles::markValue} data-flx="ui.slider.mark-value">{shown}</div>
                {has_dash.then(|| jsx! { <div className={styles::markDash} data-flx="ui.slider.mark-dash" /> })}
            </div>
        }
    };
    let (indicator_side, thumb_side) = if vertical { ("height", "bottom") } else { ("width", "inset-inline-start") };
    let (fill_styles, thumb_styles) = match visual_percent {
        Some(percent) => (fill_styles.with(indicator_side, percent.clone()), style! { thumb_side => percent }),
        None => (fill_styles, Style::new()),
    };
    let (indicator, thumb_attrs) = (styled(indicator, fill_styles), styled(thumb_attrs, thumb_styles));
    let label = aria_label.unwrap_or_else(|| tr!("Slider value"));
    let mark_side = if marker_position == MarkerPosition::Below { styles::marksBelow } else { styles::marksAbove };
    let track_node = jsx! {
        <div className={styles::sliderFrame} data-flx="ui.slider.slider-frame">
            <div
                {..root}
                className={cx![
                    styles::slider, (mini, styles::mini), (vertical, styles::vertical), (has_marks, styles::hasMarks), mark_side, class_name,
                ]}
                onPointerDown={maybe_stop}
                onClick={maybe_stop}
                data-dragging={is_interacting.get().then_some("")}
                data-flx="ui.slider.base-slider.root"
            >
                {has_marks.then(|| jsx! {
                    <div className={styles::marks} aria-hidden="true" data-flx="ui.slider.marks">
                        {marks.sorted_markers.iter().zip(&marks.marker_positions).enumerate().map(marker).collect::<Vec<_>>()}
                    </div>
                })}
                <div
                    {..control}
                    className={styles::sliderControl}
                    onPointerDownCapture={move |e: PointerEvent| {
                        let on_button = e.target_element().is_some_and(|target| target.closest("button").ok().flatten().is_some());
                        if !disabled && e.button() == 0 && !on_button {
                            begin_interaction();
                        }
                    }}
                    data-flx="ui.slider.base-slider.control.pointer-down"
                >
                    <div {..styled(track, bar_styles)} className={styles::track} data-flx="ui.slider.base-slider.track">
                        <div {..indicator} className={styles::barFill} data-flx="ui.slider.base-slider.indicator" />
                        {children}
                        <div
                            {..thumb_attrs}
                            ref={thumb}
                            className={styles::grabber}
                            onPointerEnter={move || show_tooltip.set(true)}
                            onPointerLeave={hide_unless_held}
                            data-slider-thumb="true"
                            data-flx="ui.slider.base-slider.thumb"
                        >
                            <input {..Attrs::new()
                                .set("aria-label", if aria_labelled_by.is_none() { Some(label) } else { None })
                                .set("aria-labelledby", aria_labelled_by)
                                .set("aria-valuetext", aria_value_text)
                                .on("focusin", move || if keyboard_mode().enabled() { show_tooltip.set(true) })
                                .on("focusout", hide_unless_held)
                                .on("keydown", move || show_tooltip.set(true))
                                .merge_both(input)} />
                        </div>
                    </div>
                </div>
            </div>
        </div>
    };
    let default_label = tr!("Reset slider to default value");
    let slider = if show_reset_button {
        jsx! {
            <SliderResetControls
                placement={reset_button_placement}
                canReset={factory_default_value != Some(value) && !disabled}
                onReset={reset}
                inlineLabel={reset_tooltip.clone().unwrap_or_else(|| default_label.clone())}
                label={if reset_label.is_empty() { reset_tooltip.unwrap_or(default_label).into_node() } else { reset_label }}
                accessory={reset_accessory}
            >
                {track_node}
            </SliderResetControls>
        }
    } else {
        track_node
    };
    let outer = rest.get("ref").cloned().map_or(Attrs::new(), |refs| Attrs::new().set("ref", refs));
    jsx! {
        <div className={styles::control} {..outer} data-flx="ui.slider.control">
            {slider}
            <SliderTooltipPortal
                showTooltip={show_tooltip.get()}
                shouldRender={!stick_to_markers}
                value={value}
                onValueRender={on_value_render}
                thumb={thumb}
            />
        </div>
    }
}
