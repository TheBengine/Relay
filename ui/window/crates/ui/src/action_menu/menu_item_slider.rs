// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MenuItemSlider.tsx

use super::menu;
use crate::components::slider::Slider;
use css::MenuItem as styles;
use view::prelude::*;

#[component]
pub fn MenuItemSlider(
    label: Str,
    value: f64,
    #[default(0.0)] min_value: f64,
    #[default(100.0)] max_value: f64,
    disabled: bool,
    on_change: Option<Callback<f64>>,
    on_format: Option<Callback<f64, Str>>,
    #[default(1.0)] step: f64,
    #[rest] rest: Attrs,
) -> Node {
    let local = use_state(|| value);
    use_effect(value.to_bits(), move || local.set(value));
    let now = local.get();
    let formatted = on_format.map_or_else(|| Str::from(format!("{}%", now.round())), |format| format.call(now));
    let (keyed, changed) = (on_change.clone(), on_change.clone());
    let key_down = move |event: KeyboardEvent| {
        let now = local.get();
        let next = match event.key().as_str() {
            _ if disabled => return,
            "ArrowRight" => now + step,
            "ArrowLeft" => now - step,
            "PageUp" => now + step * 10.0,
            "PageDown" => now - step * 10.0,
            "Home" => min_value,
            "End" => max_value,
            _ => return,
        };
        event.prevent_default();
        event.stop_propagation();
        let next = next.max(min_value).min(max_value);
        local.set(next);
        if let Some(change) = &keyed {
            change.call(next);
        }
    };
    let changing = move |next: f64| {
        local.set(next);
        if let Some(change) = &changed {
            change.call(next);
        }
    };
    let stop = |event: AnyEvent| event.stop_propagation();
    jsx! {
        <menu::Item className={cx![styles::sliderItem, (disabled, styles::disabled)]} disabled={disabled} label={label.clone()}
            role="slider" aria-label={label.clone()} aria-valuemin={min_value} aria-valuemax={max_value} aria-valuenow={now}
            aria-valuetext={formatted.clone()} aria-orientation="horizontal" onKeyDown={key_down}
            {..rest.without(&["data-flx"])} data-flx="ui.action-menu.menu-item-slider.slider-item">
            <div role="presentation" onPointerDown={stop} onMouseDown={stop} onClick={stop} style={style! { "width" => "100%" }}
                data-flx="ui.action-menu.menu-item-slider.presentation.stop-propagation">
                <div className={styles::sliderHeader} data-flx="ui.action-menu.menu-item-slider.slider-header">
                    <span className={styles::sliderLabel} data-flx="ui.action-menu.menu-item-slider.slider-label">{label}</span>
                    <span className={styles::sliderValue} data-flx="ui.action-menu.menu-item-slider.slider-value">{formatted}</span>
                </div>
                <div className={styles::sliderContainer} data-flx="ui.action-menu.menu-item-slider.slider-container">
                    <Slider defaultValue={now} factoryDefaultValue={100.0} minValue={min_value} maxValue={max_value} disabled={disabled}
                        onValueChange={on_change} asValueChanges={changing} mini value={now} step={step}
                        data-flx="ui.action-menu.menu-item-slider.slider" />
                </div>
            </div>
        </menu::Item>
    }
}
