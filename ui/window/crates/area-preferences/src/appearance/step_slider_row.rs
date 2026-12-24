// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/appearance_tab/StepSliderRow.tsx

use css::StepSliderRow as styles;
use ui::components::slider::{MarkerPosition, Slider};
use view::prelude::*;

/// Which of the stops is nearest.
pub fn nearest(stops: &[f64], value: f64) -> f64 {
    let mut nearest = stops[0];
    for stop in stops {
        if (stop - value).abs() < (nearest - value).abs() {
            nearest = *stop;
        }
    }
    nearest
}

/// A slider that knows only the stops.
#[component]
pub fn StepSliderRow(
    label: Str,
    stops: &'static [f64],
    value: f64,
    default_value: f64,
    labelled_stops: Vec<f64>,
    format_value: Callback<f64, Str>,
    format_accessible_value: Callback<f64, Str>,
    on_change: Callback<f64>,
    action: Node,
    data_flx: Str,
) -> Node {
    let label_id = use_id();
    let flx = |part: &str| format!("{data_flx}.{part}");
    let index_of = |value: f64| stops.iter().position(|stop| *stop == value).unwrap_or(0) as f64;
    let marker = with!((format_value) move |index: f64| {
        let stop = stops[index as usize];
        // The source gives an empty text, not nothing: its line on the slider is still drawn.
        if labelled_stops.contains(&stop) { format_value.call(stop).into_node() } else { Node::fragment(Vec::new()) }
    });
    let change = move |index: f64| {
        if let Some(next) = stops.get(index.round() as usize).filter(|next| **next != value) {
            on_change.call(*next);
        }
    };
    jsx! {
        <div className={styles::row} data-flx={flx("row")}>
            <div className={styles::header} data-flx={flx("header")}>
                <div className={styles::titleRow} data-flx={flx("title-row")}>
                    <span id={label_id.clone()} className={styles::label} data-flx={flx("label")}>{label}</span>
                    {action}
                </div>
                <span className={styles::value} aria-hidden="true" data-flx={flx("value")}>{format_value.call(value)}</span>
            </div>
            <Slider defaultValue={index_of(value)} value={index_of(value)} factoryDefaultValue={index_of(default_value)}
                minValue={0.0} maxValue={(stops.len() - 1) as f64} step={1.0} markers={(0..stops.len()).map(|index| index as f64).collect::<Vec<_>>()}
                stickToMarkers markerPosition={MarkerPosition::Below} ariaLabelledBy={label_id}
                ariaValueText={format_accessible_value.call(value)} onMarkerRender={marker} onValueChange={change} data-flx={flx("slider")} />
        </div>
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_nearest_stop() {
        let stops = [12.0, 14.0, 15.0, 16.0];
        assert_eq!([3.0, 13.0, 14.6, 99.0].map(|value| super::nearest(&stops, value)), [12.0, 12.0, 15.0, 16.0]);
    }
}
