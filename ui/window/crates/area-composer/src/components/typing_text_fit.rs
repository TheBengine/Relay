// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/TypingUsers.tsx

//! How much of the names of those who write fits beside the slowmode sign.

use css::TypingUsers as styles;
use state::typing::typing_send_throttle::TYPING_ROLLING_OVERFLOW_SLACK_PX;
use crate::utils::graphemes;
use view::prelude::*;

const TYPING_NAME_MIN_WIDTH_PX: f64 = 64.0;
const TYPING_SINGLE_NAME_MIN_WIDTH_PX: f64 = 24.0;
const TYPING_NAME_ELLIPSIS: &str = "\u{2026}";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TypingTextFit {
    pub overflowing: bool,
    /// Shortened names, if they need to be.
    pub display_names: Option<Vec<Str>>,
}

/// The width that no name may exceed for all of them to fit in `budget`.
fn get_name_width_cap(name_widths: &[f64], budget: f64) -> Option<f64> {
    let mut sorted = name_widths.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mut remaining = budget;
    for (index, width) in sorted.iter().enumerate() {
        let share = remaining / (sorted.len() - index) as f64;
        if *width > share {
            return Some(share.floor());
        }
        remaining -= width;
    }
    None
}

fn measure_probe_width(probe: &HtmlElement, text: &str) -> f64 {
    probe.set_text_content(Some(text));
    probe.get_bounding_client_rect().width()
}

fn truncate_name_to_width(probe: &HtmlElement, name: &str, max_width: f64) -> String {
    if measure_probe_width(probe, name) <= max_width {
        return name.to_string();
    }
    let graphemes = graphemes::split(name);
    let shortened = |count: usize| {
        let kept: String = graphemes.iter().take(count).map(String::as_str).collect();
        format!("{}{TYPING_NAME_ELLIPSIS}", kept.trim_end())
    };
    let (mut low, mut high) = (1, graphemes.len().saturating_sub(1));
    let mut best = format!("{}{TYPING_NAME_ELLIPSIS}", graphemes.first().map_or("", String::as_str));
    while low <= high {
        let middle = (low + high) / 2;
        let candidate = shortened(middle);
        if measure_probe_width(probe, &candidate) <= max_width {
            best = candidate;
            low = middle + 1;
        } else {
            high = middle - 1;
        }
    }
    best
}

/// None: it does not fit at all.
fn fit_name_width_cap(name_widths: &[f64], fixed_width: f64, available_width: f64, min_width: f64) -> Option<Option<f64>> {
    if name_widths.is_empty() {
        return (fixed_width <= available_width).then_some(None);
    }
    match get_name_width_cap(name_widths, available_width - fixed_width) {
        Some(cap) if cap < min_width => None,
        cap => Some(cap),
    }
}

fn get_display_names(names: &[HtmlElement], probe: &HtmlElement, name_width_cap: Option<f64>) -> Option<Vec<Str>> {
    let style = view::dom::window().get_computed_style(names.first()?).ok().flatten()?;
    let default_cap = style.get_property_value("max-width").ok().map(|width| view::js_sys::parse_float(&width));
    let cap = match default_cap.filter(|cap| cap.is_finite()) {
        Some(default_cap) => default_cap.min(name_width_cap.unwrap_or(default_cap)),
        None => name_width_cap?,
    };
    let full: Vec<String> = names.iter().map(|name| name.text_content().unwrap_or_default()).collect();
    let shown: Vec<String> = full.iter().map(|name| truncate_name_to_width(probe, name, cap)).collect();
    probe.set_text_content(Some(""));
    (shown != full).then(|| shown.into_iter().map(Str::from).collect())
}

pub fn measure_typing_text_fit(
    container: &HtmlElement,
    row: &HtmlElement,
    text: &HtmlElement,
    measure: &HtmlElement,
    probe: &HtmlElement,
    typing_user_count: usize,
) -> TypingTextFit {
    let width = |element: &HtmlElement| element.get_bounding_client_rect().width();
    let chrome_width = width(row) - width(text);
    let available_width = f64::from(container.client_width()) - chrome_width - TYPING_ROLLING_OVERFLOW_SLACK_PX;
    let found = measure.get_elements_by_class_name(styles::username);
    let names: Vec<HtmlElement> = (0..found.length()).filter_map(|at| found.item(at)?.dyn_into().ok()).collect();
    let name_widths: Vec<f64> = names.iter().map(width).collect();
    let fixed_width = width(measure) - name_widths.iter().sum::<f64>();
    let min_width = if typing_user_count == 1 { TYPING_SINGLE_NAME_MIN_WIDTH_PX } else { TYPING_NAME_MIN_WIDTH_PX };
    if let Some(cap) = fit_name_width_cap(&name_widths, fixed_width, available_width, min_width) {
        return TypingTextFit { overflowing: false, display_names: get_display_names(&names, probe, cap) };
    }
    if typing_user_count == 1 {
        let display_names = get_display_names(&names, probe, Some(TYPING_SINGLE_NAME_MIN_WIDTH_PX));
        return TypingTextFit { overflowing: false, display_names };
    }
    TypingTextFit { overflowing: true, display_names: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_share_what_short_ones_leave() {
        assert_eq!(get_name_width_cap(&[50.0, 60.0], 120.0), None);
        assert_eq!(get_name_width_cap(&[200.0, 40.0, 180.0], 240.0), Some(100.0));
        assert_eq!(fit_name_width_cap(&[200.0, 200.0], 50.0, 150.0, 64.0), None);
        assert_eq!(fit_name_width_cap(&[], 50.0, 40.0, 64.0), None);
        assert_eq!(fit_name_width_cap(&[], 50.0, 60.0, 64.0), Some(None));
    }
}
