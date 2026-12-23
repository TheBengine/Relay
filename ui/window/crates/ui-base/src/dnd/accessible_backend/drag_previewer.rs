// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-accessible-backend 2.1: DragPreviewer.js

use crate::dnd::dnd_core::DragDropMonitor;
use view::prelude::*;
use view::web::Element;

/// A copy of what is dragged, beside the target that is chosen.
/// Its `svg` is no real one (the source makes it with `createElement`), and so neither here.
pub(super) struct DragPreviewer {
    container: HtmlElement,
    svg: Element,
    foreign_object: Element,
}

impl DragPreviewer {
    pub fn new() -> Option<Self> {
        let make = |tag| dom::document().create_element(tag).ok();
        let (container, svg, foreign_object) = (make("div")?, make("svg")?, make("foreignObject")?);
        container.set_class_name("drag-previewer");
        let _ = container.set_attribute("style", "z-index: 1000;");
        svg.append_child(&foreign_object).ok()?;
        container.append_child(&svg).ok()?;
        Some(Self { container: container.dyn_into().ok()?, svg, foreign_object })
    }

    pub fn attach(&self) {
        if let Some(body) = dom::document().body() {
            let _ = body.append_child(&self.container);
        }
    }

    pub fn detach(&self) {
        if let Some(body) = dom::document().body().filter(|body| body.contains(Some(&self.container))) {
            let _ = body.remove_child(&self.container);
        }
    }

    pub fn create_drag_preview(&self, source: &Element) {
        let rect = source.get_bounding_client_rect();
        let (width, height) = (rect.width().to_string(), rect.height().to_string());
        for (element, name, value) in [
            (&self.svg, "viewBox", &*format!("0 0 {width} {height}")),
            (&self.svg, "width", &width),
            (&self.svg, "height", &height),
            (&self.foreign_object, "x", "0"),
            (&self.foreign_object, "y", "0"),
            (&self.foreign_object, "width", &width),
            (&self.foreign_object, "height", &height),
        ] {
            let _ = element.set_attribute(name, value);
        }
        if let Ok(copy) = source.clone_node_with_deep(true) {
            let _ = self.foreign_object.append_child(&copy);
        }
    }

    pub fn render(&self, monitor: &DragDropMonitor) {
        let Some(offset) = monitor.get_source_client_offset() else { return };
        if !monitor.is_dragging() {
            return;
        }
        let style = self.container.style();
        let _ = style.set_property("position", "fixed");
        let _ = style.set_property("left", &format!("{}px", offset.x + 30.0));
        let _ = style.set_property("top", &format!("{}px", offset.y + 15.0));
    }

    pub fn clear(&self) {
        self.foreign_object.set_inner_html("");
    }
}
