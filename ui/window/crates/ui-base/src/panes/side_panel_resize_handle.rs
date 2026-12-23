// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/resizable_pane/SidePanelResizeHandle.tsx

use crate::theme::rem_from_px::REM_BASE_PX;
use crate::utils::client_point::client_point;
use crate::utils::later::later;
use css::SidePanelResizeHandle as styles;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

fn root_font_size(document: &web::Document) -> Option<f64> {
    let window = document.default_view().unwrap_or_else(dom::window);
    let style = window.get_computed_style(&document.document_element()?).ok()??;
    let size = style.get_property_value("font-size").ok()?.trim_end_matches("px").parse::<f64>().ok()?;
    (size != 0.0).then_some(size)
}

/// The left edge of a panel that stands at the right: `on_resize` hears the width it is pulled to.
#[component]
pub fn SidePanelResizeHandle(width: f64, on_resize: Callback<f64>, #[rest] rest: Attrs) -> Node {
    let on_pointer_down = move |e: PointerEvent| {
        e.prevent_default();
        let start_x = client_point(&e).0;
        let handle = e.current_target();
        let document = handle.owner_document().unwrap_or_else(dom::document);
        let window = document.default_view().unwrap_or_else(dom::window);
        let rem = root_font_size(&document).unwrap_or(REM_BASE_PX);
        let rendered = handle
            .parent_element()
            .map_or(width, |panel| panel.get_bounding_client_rect().width() * REM_BASE_PX / rem);
        let start_width = width.min(rendered);
        // They keep themselves, also when this component goes away before the pointer is let go.
        let listeners: Rc<RefCell<Vec<Listener>>> = Rc::default();
        let on_resize = on_resize.clone();
        let moved = Listener::new(&window, "pointermove", move |e: web::PointerEvent| {
            on_resize.call(start_width + (start_x - client_point(&e).0));
        });
        let end = |kind| {
            Listener::new(&window, kind, with!((listeners) move |_: web::Event| later(listeners.take())))
        };
        let all = vec![moved, end("pointerup"), end("pointercancel")];
        listeners.replace(all);
    };
    jsx! {
        <div className={styles::handle} role="separator" aria-orientation="vertical" onPointerDown={on_pointer_down}
            {..rest} />
    }
}
