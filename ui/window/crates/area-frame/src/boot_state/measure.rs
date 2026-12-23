// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useSkeletonLayoutMemoryCapture.ts

//! How large parts of the window are, at the usual text size. Parts are named by their `data-flx`.

use ui_base::theme::rem_from_px::rem_scale;
use view::prelude::*;

const MAX_MEASURED_PX: f64 = 4096.0;

fn selected(within: &web::Node, selector: &str) -> Vec<web::Element> {
    let found = match within.dyn_ref::<web::Document>() {
        Some(document) => document.query_selector_all(selector),
        None => match within.dyn_ref::<web::Element>() {
            Some(element) => element.query_selector_all(selector),
            None => return Vec::new(),
        },
    };
    let Ok(found) = found else { return Vec::new() };
    (0..found.length()).filter_map(|at| found.item(at)?.dyn_into().ok()).collect()
}

pub fn all(within: &web::Node, name: &str) -> Vec<web::Element> {
    selected(within, &format!("[data-flx=\"{name}\"]"))
}

pub fn first(within: &web::Node, name: &str) -> Option<web::Element> {
    all(within, name).into_iter().next()
}

/// How many parts there are whose names begin like this and that hold something.
pub fn count(beginning: &str) -> usize {
    let found = selected(&dom::document(), &format!("[data-flx^=\"{beginning}\"]"));
    found.iter().filter(|part| part.child_element_count() > 0).count()
}

fn usual(px: f64) -> u32 {
    let px = px / rem_scale(&dom::document());
    if px.is_finite() { px.round().clamp(0.0, MAX_MEASURED_PX) as u32 } else { 0 }
}

/// 0 for what is not there.
pub fn width(of: Option<&web::Element>) -> u32 {
    of.map_or(0, |of| usual(of.get_bounding_client_rect().width()))
}

pub fn height(of: Option<&web::Element>) -> u32 {
    of.map_or(0, |of| usual(of.get_bounding_client_rect().height()))
}

/// How wide the text in it is, where it is narrower than its box.
pub fn text_width(of: Option<&web::Element>) -> u32 {
    let measure = |of: &web::Element| {
        let range = dom::document().create_range().ok()?;
        range.select_node_contents(of).ok()?;
        Some(usual(range.get_bounding_client_rect().width().min(of.get_bounding_client_rect().width())))
    };
    of.and_then(measure).unwrap_or(0)
}
