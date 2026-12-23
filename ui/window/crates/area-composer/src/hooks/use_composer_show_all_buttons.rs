// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/hooks/useComposerShowAllButtons.ts

use std::cell::Cell;
use std::rc::Rc;
use view::prelude::*;

const SHOW_ALL_BUTTONS_MIN_WIDTH_PX: f64 = 500.0;

fn content_box_width(element: &HtmlElement) -> f64 {
    let style = dom::window().get_computed_style(element).ok().flatten();
    let padding = |side| {
        let value = style.as_ref().and_then(|style| style.get_property_value(side).ok()).unwrap_or_default();
        value.trim_end_matches("px").parse::<f64>().unwrap_or(0.0)
    };
    (f64::from(element.client_width()) - padding("padding-left") - padding("padding-right")).round()
}

/// `container`: the field and its buttons.
pub fn use_composer_show_all_buttons(container: Ref<Option<HtmlElement>>) -> bool {
    let show_all_buttons = use_state(|| true);
    use_layout_effect((), move || {
        let container = container.get()?;
        let apply = move |width: f64| {
            let shows = width > SHOW_ALL_BUTTONS_MIN_WIDTH_PX;
            if rx::untracked(|| show_all_buttons.get()) != shows {
                show_all_buttons.set(shows);
            }
        };
        if container.client_width() > 0 {
            apply(content_box_width(&container));
        }
        let frame: Rc<Cell<Option<Frame>>> = Rc::default();
        Some(ResizeWatch::new(&[&container], move |entries| {
            if let Some(entry) = entries.first() {
                let width = entry.content_rect().width().round();
                frame.set(Some(Frame::next(move |_| apply(width))));
            }
        }))
    });
    show_all_buttons.get()
}
