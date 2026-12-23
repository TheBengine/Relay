// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/components/RelayControls.tsx

use css::RelaySettings as styles;
use host::relay::RelayError;
use view::prelude::*;

pub fn format_number(value: f64, unit: &str) -> String {
    let digits = if value.abs() >= 100.0 || value.fract() == 0.0 { 0 } else { 1 };
    let text = String::from(js_sys::Number::from(value).to_fixed(digits).unwrap_or_default());
    match unit {
        ":1" => format!("{text}:1"),
        "%" => format!("{text} %"),
        "" => text,
        unit => format!("{text} {unit}"),
    }
}

#[component]
pub fn Note(children: Node) -> Node {
    jsx! { <p className={styles::note}>{children}</p> }
}

/// The core's refusal for one field, under the control that sent it.
#[component]
pub fn FieldError(error: Option<RelayError>, field: Option<Str>) -> Node {
    let Some(error) = error else { return Node::Empty };
    if let (Some(field), Some(of)) = (&field, &error.field) {
        if !of.is_empty() && !of.starts_with(field.as_str()) {
            return Node::Empty;
        }
    }
    jsx! { <p className={styles::fieldError} role="alert">{error.message}</p> }
}

/// A level bar with an optional marker (the voice-activity threshold).
#[component]
pub fn LevelMeter(level: f64, marker: Option<f64>) -> Node {
    let pct = |v: f64| format!("{}%", v.clamp(0.0, 1.0) * 100.0);
    jsx! {
        <div className={styles::meter} role="meter" aria-valuemin={0} aria-valuemax={1} aria-valuenow={level}>
            <div className={styles::meterFill} style={style! { "width" => pct(level) }} />
            {marker.map(|marker| jsx! { <div className={styles::meterMarker} style={style! { "left" => pct(marker) }} /> })}
        </div>
    }
}

/// A labelled slider that sends its value when the pointer is released.
#[component]
pub fn SliderRow(
    id: Str,
    label: Node,
    description: Node,
    value: f64,
    min: f64,
    max: f64,
    step: Option<f64>,
    unit: Str,
    /// The value "reset" goes back to.
    factory_default: f64,
    /// Shown values may be scaled, for example gain 1.5 shown as 150 %.
    #[default(1.0)]
    scale: f64,
    disabled: bool,
    on_change: Callback<f64>,
) -> Node {
    // TODO: ui::components::slider (Slider and SliderResetIconButton) when it is there.
    let _ = (min, max, step, factory_default, disabled, on_change);
    jsx! {
        <div className={styles::sliderBlock} data-flx={format!("relay.slider.{id}")}>
            <div className={styles::sliderLabelRow}><div className={styles::sliderLabel}>{label}</div></div>
            {format_number(value * scale, &unit)}
            {(!description.is_empty()).then(|| jsx! { <p className={styles::note}>{description}</p> })}
        </div>
    }
}

/// A label and a list to choose from.
#[component]
pub fn ChoiceRow(
    id: Str,
    label: Node,
    description: Node,
    value: Str,
    /// Value and label.
    options: Vec<(Str, Str)>,
    disabled: bool,
    on_change: Callback<Str>,
) -> Node {
    // TODO: CompactComboboxRow (area-preferences or ui::combobox) when it is there.
    let _ = (id, options, disabled, on_change);
    jsx! { <div>{label}{value}{description}</div> }
}
