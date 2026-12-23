// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/resizable_pane/SidePanelResizeHandle.tsx

use crate::components::slider::position;
use css::SidePanelResizeHandle as styles;
use view::prelude::*;

/// The edge between the middle and the panel on the right. Widths are for a root font size of 16 px.
#[component]
pub fn SidePanelResizeHandle(width: f64, on_resize: Callback<f64>, #[rest] rest: Attrs) -> Node {
    let dragging = use_ref(Vec::<Listener>::new);
    let start = move |e: PointerEvent| {
        e.prevent_default();
        let Some((start_x, _)) = position(&e) else { return };
        let window = dom::window();
        let root = dom::document().document_element();
        let root_style = root.and_then(|root| window.get_computed_style(&root).ok().flatten());
        let font_size = root_style.and_then(|style| style.get_property_value("font-size").ok());
        let font_size = font_size.and_then(|size| size.trim_end_matches("px").parse().ok()).filter(|size: &f64| *size > 0.0);
        let panel = e.current_target().parent_element();
        let rendered = panel.map_or(width, |panel| panel.get_bounding_client_rect().width() * 16.0 / font_size.unwrap_or(16.0));
        let start_width = width.min(rendered);
        let on_resize = on_resize.clone();
        let moved = Listener::new(&window, "pointermove", move |e: web::PointerEvent| {
            if let Some((x, _)) = position(&e) {
                on_resize.call(start_width + (start_x - x));
            }
        });
        let end = |kind| Listener::new(&window, kind, move |_: web::PointerEvent| dragging.set(Vec::new()));
        dragging.set(vec![moved, end("pointerup"), end("pointercancel")]);
    };
    jsx! {
        <div className={styles::handle} role="separator" aria-orientation="vertical" onPointerDown={start} {..rest} />
    }
}
