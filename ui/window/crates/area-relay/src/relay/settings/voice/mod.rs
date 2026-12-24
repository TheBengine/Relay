// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod call_sections;
pub mod input_mode_section;
pub mod processing_sections;
pub mod quality_section;
pub mod sounds_section;
pub mod video_sections;
pub mod voice_sections;

use crate::relay::components::relay_controls::{choice, said, FlowOption, SliderRow};
use crate::relay::state::audio_types::{AudioCatalog, AudioSettings, CatalogOption};
use crate::relay::state::relay_audio_settings::relay_audio;
use serde_json::json;
use ui::components::form::Switch;
use ui::radio_group::RadioOption;
use view::prelude::*;
use view::IntoNode;

/// A switch for one setting of the draft.
fn setting_switch(draft: &AudioSettings, field: &'static str, flx: &'static str, label: &'static str, description: &'static str) -> Node {
    let description = if description.is_empty() { Node::default() } else { said(description) };
    jsx! {
        <Switch label={said(label)} description={description} value={draft.is_on(field)}
            onChange={move |on: bool| relay_audio().set(json!({ field: on }))} data-flx={flx} />
    }
}

/// A slider for one setting of the draft that is a whole number.
struct Whole {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    field: &'static str,
    step: f64,
    unit: &'static str,
}
impl Whole {
    fn draw(self, draft: &AudioSettings, catalog: &AudioCatalog) -> Node {
        let Whole { id, label, description, field, step, unit } = self;
        let (min, max) = catalog.limits_of(field);
        let description = if description.is_empty() { Node::default() } else { said(description) };
        jsx! {
            <SliderRow id={id} label={said(label)} description={description} value={draft.number(field)} min={min} max={max} step={step} unit={unit}
                factoryDefault={catalog.defaults.number(field)} onChange={move |value: f64| relay_audio().set(json!({ field: value.round() }))} />
        }
    }
}

/// A slider for a share of something, shown in percent.
fn percent_slider(id: &'static str, label: &'static str, field: &'static str, draft: &AudioSettings, catalog: &AudioCatalog) -> Node {
    jsx! {
        <SliderRow id={id} label={said(label)} value={draft.number(field)} min={0.0} max={1.0} scale={100.0} step={1.0} unit="%"
            factoryDefault={catalog.defaults.number(field)} onChange={move |value: f64| relay_audio().set(json!({ field: value }))} />
    }
}

fn radio_options(options: &[CatalogOption]) -> Vec<RadioOption> {
    options.iter().map(|of| RadioOption::new(of.value.clone(), of.label.clone()).desc(of.description.clone())).collect()
}
fn row_options(options: &[CatalogOption]) -> Vec<FlowOption> {
    options.iter().map(|of| choice(of.value.clone(), of.label.clone())).collect()
}
/// What is said about the chosen one.
fn description_of(options: &[CatalogOption], value: Option<&Str>) -> Node {
    options.iter().find(|of| Some(&of.value) == value).and_then(|of| of.description.clone()).into_node()
}
