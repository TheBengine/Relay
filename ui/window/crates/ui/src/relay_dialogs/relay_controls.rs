// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/components/RelayControls.tsx

//! Small building blocks for settings that only Relay has, made of the same controls as the rest.

use super::FlowOption;
use crate::combobox::{ComboboxOption, CompactComboboxRow, CompactComboboxWidth};
use crate::components::slider::{can_reset_slider_value, Slider, SliderResetIconButton};
use css::RelaySettings as styles;
use view::prelude::*;

pub fn format_number(value: f64, unit: &str) -> String {
    let digits = if value.abs() >= 100.0 || value.fract() == 0.0 { 0 } else { 1 };
    // As in the source, which rounds a half away from zero; `format!` would round it to even.
    let text = js_sys::Number::from(value).to_fixed(digits).map_or_else(|_| value.to_string(), String::from);
    match unit {
        "" => text,
        ":1" => format!("{text}:1"),
        _ => format!("{text} {unit}"),
    }
}

/// A labelled slider that sends its value when the pointer is released. `scale`: a gain of 1.5 is
/// shown as 150 %. `factory_default` is the value "reset" goes back to.
#[component]
pub fn SliderRow(
    id: Str,
    label: Node,
    description: Node,
    value: f64,
    min: f64,
    max: f64,
    step: Option<f64>,
    unit: Option<Str>,
    factory_default: f64,
    #[default(1.0)] scale: f64,
    disabled: bool,
    on_change: Callback<f64>,
) -> Node {
    let shown = value * scale;
    let (low, high) = (min * scale, max * scale);
    let unit = unit.unwrap_or_default();
    let name = match &label {
        Node::Text(text) => Some(text.clone()),
        _ => None,
    };
    jsx! {
        <div className={styles::sliderBlock} data-flx={format!("relay.slider.{id}")}>
            <div className={styles::sliderLabelRow}>
                <div className={styles::sliderLabel}>{label}</div>
                <SliderResetIconButton
                    canReset={can_reset_slider_value(shown, factory_default * scale, disabled)}
                    onReset={with!((on_change) move || on_change.call(factory_default))}
                    ariaLabel="Reset to default"
                    dataFlx={format!("relay.slider.{id}.reset")}
                />
            </div>
            <Slider
                value={shown}
                defaultValue={shown}
                factoryDefaultValue={factory_default * scale}
                minValue={low}
                maxValue={high}
                step={step.unwrap_or(if high - low > 50.0 { 1.0 } else { 0.1 })}
                disabled={disabled}
                onValueRender={move |value: f64| format_number(value, &unit).into_node()}
                onValueChange={move |next: f64| on_change.call(next / scale)}
                ariaLabel={name}
                data-flx={format!("relay.slider.{id}.control")}
            />
            {(!description.is_empty()).then(|| jsx!(<p className={styles::note}>{description}</p>))}
        </div>
    }
}

/// One of a few values, picked from a list that can be searched.
#[component]
pub fn ChoiceRow(
    id: Str,
    label: Node,
    description: Node,
    value: Str,
    options: Vec<FlowOption>,
    disabled: bool,
    on_change: Callback<Str>,
) -> Node {
    let options = options.into_iter().map(|option| ComboboxOption::new(option.value, option.label));
    jsx! {
        <CompactComboboxRow
            label={label}
            description={description}
            value={value}
            options={options.collect::<Vec<_>>()}
            onChange={move |next: Option<Str>| on_change.call(next.unwrap_or_default())}
            disabled={disabled}
            controlWidth={CompactComboboxWidth::Wide}
            menuMinWidth={280.0}
            dataFlx={format!("relay.choice.{id}")}
        />
    }
}

#[component]
pub fn Note(children: Node) -> Node {
    jsx!(<p className={styles::note}>{children}</p>)
}

/// A refusal by the client.
#[derive(Clone, PartialEq, Debug)]
pub struct Refusal {
    pub message: Str,
    pub field: Option<Str>,
}

/// The refusal for one field, under the control that sent it.
#[component]
pub fn FieldError(error: Option<Refusal>, field: Option<Str>) -> Node {
    let Some(Refusal { message, field: refused }) = error else { return Node::Empty };
    if let (Some(field), Some(refused)) = (field.filter(|field| !field.is_empty()), refused.filter(|refused| !refused.is_empty())) {
        if !refused.starts_with(&*field) {
            return Node::Empty;
        }
    }
    jsx!(<p className={styles::fieldError} role="alert">{message}</p>)
}

/// A bar for how loud it is, with a mark where the voice counts as speech.
#[component]
pub fn LevelMeter(level: f64, marker: Option<f64>) -> Node {
    let percent = |value: f64| format!("{}%", value.clamp(0.0, 1.0) * 100.0);
    jsx! {
        <div className={styles::meter} role="meter" aria-valuemin={0} aria-valuemax={1} aria-valuenow={level}>
            <div className={styles::meterFill} style={style! { "width" => percent(level) }} />
            {marker.map(|marker| jsx!(<div className={styles::meterMarker} style={style! { "left" => percent(marker) }} />))}
        </div>
    }
}
