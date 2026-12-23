// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useResizablePane.ts

use super::resizable_pane_size::{
    clamp_size, position_offset, read_stored, store, usable_zoom_factor, AnchorRect, ResizablePaneWidthSnap,
};
use super::{PaneSize, ResizeEdge};
use crate::popover::{
    use_popout_resize_position_controller, PopoutResizePositionController, PopoutResizePositionOffset,
    PopoutResizePositionSession,
};
use crate::utils::client_point::client_point;
use crate::utils::later::later;
use host::storage::app;
use view::prelude::*;
use view::web::Document;

pub const RESIZABLE_PANE_DEFAULT_VIEWPORT_PADDING: f64 = 16.0;
const KEYBOARD_STEP: f64 = 8.0;
const KEYBOARD_LARGE_STEP: f64 = 32.0;
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct UseResizablePaneOptions {
    /// Under this name the size is kept, see `host::storage::keys`.
    pub storage_key: &'static str,
    pub default_size: PaneSize,
    pub min_size: PaneSize,
    pub width_snap: Option<ResizablePaneWidthSnap>,
    pub viewport_padding: f64,
    /// The page's root has it during the pull, and `cursor_property` with the pointer to show.
    pub resizing_class_name: &'static str,
    pub cursor_property: &'static str,
}

struct Pull {
    edge: ResizeEdge,
    handle: HtmlElement,
    root: HtmlElement,
    document: Document,
    pointer_id: i32,
    session: PopoutResizePositionSession,
    start_x: f64,
    start_y: f64,
    start: PaneSize,
    start_offset: PopoutResizePositionOffset,
    anchor: AnchorRect,
    zoom: f64,
    latest: PaneSize,
    latest_offset: PopoutResizePositionOffset,
    blur: Listener,
}

/// What [`use_resizable_pane`] answers. `Copy`.
#[derive(Clone, Copy, PartialEq)]
pub struct ResizablePane {
    container: Ref<Option<HtmlElement>>,
    options: Ref<UseResizablePaneOptions>,
    controller: Ref<PopoutResizePositionController>,
    shown_size: State<PaneSize>,
    edge: State<Option<ResizeEdge>>,
    pull: Ref<Option<Pull>>,
    size: Ref<PaneSize>,
    is_mounted: Ref<bool>,
}

struct Measured {
    document: Document,
    size: PaneSize,
    anchor: AnchorRect,
    zoom: f64,
}

/// `<div ref={container} style={style! { "width" => rem_from_px(pane.size().width), .. }}><ResizablePaneHandles pane={pane} ../>`:
/// the user pulls at its edges, or uses the arrow keys on them, and the size is kept.
/// A popout has to provide `POPOUT_RESIZE_POSITION_CONTEXT` around it.
pub fn use_resizable_pane(container: Ref<Option<HtmlElement>>, given: UseResizablePaneOptions) -> ResizablePane {
    let position = use_popout_resize_position_controller();
    let options = use_ref(|| given);
    options.set(given);
    let controller = use_ref(|| position.clone());
    controller.set(position);
    let first = use_memo((), || {
        let requested = read_stored(given.storage_key).unwrap_or(given.default_size);
        clamp(&given, requested, &document_of(container), None)
    });
    let pane = ResizablePane {
        container,
        options,
        controller,
        shown_size: use_state(|| first),
        edge: use_state(|| None),
        pull: use_ref(|| None),
        size: use_ref(|| first),
        is_mounted: use_ref(|| true),
    };
    use_effect((), move || {
        pane.is_mounted.set(true);
        move || {
            pane.is_mounted.set(false);
            pane.finalize(false, false);
        }
    });
    use_effect((), move || {
        let window = pane.document().default_view()?;
        pane.clamp_current_size();
        let clamp = move |_: web::Event| pane.clamp_current_size();
        let mut listeners = vec![Listener::new(&window, "resize", clamp)];
        if let Some(viewport) = window.visual_viewport() {
            listeners.extend(["resize", "scroll"].map(|kind| Listener::new(&viewport, kind, clamp)));
        }
        Some(move || drop(listeners))
    });
    pane
}

fn document_of(container: Ref<Option<HtmlElement>>) -> Document {
    container.get().and_then(|container| container.owner_document()).unwrap_or_else(dom::document)
}

fn clamp(
    options: &UseResizablePaneOptions,
    size: PaneSize,
    document: &Document,
    anchor: Option<(ResizeEdge, AnchorRect)>,
) -> PaneSize {
    clamp_size(size, options.min_size, options.width_snap, options.viewport_padding, document, anchor)
}

fn stop(e: &KeyboardEvent) {
    e.prevent_default();
    e.stop_propagation();
}

impl ResizablePane {
    /// In px at the usual text size.
    pub fn size(self) -> PaneSize {
        self.shown_size.get()
    }
    /// At which edge the user is pulling now.
    pub fn resize_edge(self) -> Option<ResizeEdge> {
        self.edge.get()
    }
    pub fn reset_size(self) {
        self.reset_size_from_edge(None);
    }

    /// `getHandleProps(edge)`: `<button {..pane.handle_props(ResizeEdge::Left)} />`.
    pub fn handle_props(self, edge: ResizeEdge) -> Attrs {
        let end = move |e: PointerEvent| self.pointer_end(&e);
        Attrs::new()
            .on("pointerdown", move |e: PointerEvent| self.pointer_down(edge, &e))
            .on("pointermove", move |e: PointerEvent| self.pointer_move(&e))
            .on("pointerup", end)
            .on("pointercancel", end)
            .on("lostpointercapture", end)
            .on("dblclick", move |e: MouseEvent| {
                e.prevent_default();
                e.stop_propagation();
                self.reset_size_from_edge(Some(edge));
            })
            .on("keydown", move |e: KeyboardEvent| self.key_down(edge, &e))
    }

    fn document(self) -> Document {
        document_of(self.container)
    }
    fn clamp(self, size: PaneSize, document: &Document, anchor: Option<(ResizeEdge, AnchorRect)>) -> PaneSize {
        clamp(&self.options.get(), size, document, anchor)
    }

    fn publish_size(self, size: PaneSize) {
        self.size.set(size);
        if self.is_mounted.get() {
            self.shown_size.set(size);
        }
    }

    fn clamp_current_size(self) {
        if self.pull.with(Option::is_some) {
            return;
        }
        let next = self.clamp(self.size.get(), &self.document(), None);
        if next != self.size.get() {
            self.publish_size(next);
        }
    }

    fn finalize(self, publish_inactive: bool, persist: bool) {
        let publish_inactive = publish_inactive && self.is_mounted.get();
        if let Some(pull) = self.pull.take() {
            // It may be the listener itself that called this.
            later(pull.blur);
            let options = self.options.get();
            let _ = pull.root.class_list().remove_1(options.resizing_class_name);
            let _ = pull.root.style().remove_property(options.cursor_property);
            pull.session.finish.call(pull.latest_offset);
            if pull.handle.has_pointer_capture(pull.pointer_id) {
                let _ = pull.handle.release_pointer_capture(pull.pointer_id);
            }
            if persist {
                store(options.storage_key, pull.latest);
            }
        }
        if publish_inactive {
            self.edge.set(None);
        }
    }

    /// What the container really measures, which other rules of the page may have made smaller.
    fn measure(self, document: Document) -> Option<Measured> {
        let container = self.container.get().filter(|it| it.owner_document().as_ref() == Some(&document))?;
        let rect = container.get_bounding_client_rect();
        let zoom = usable_zoom_factor(&document);
        let known = self.size.get();
        let size = PaneSize {
            width: if rect.width() > 0.0 { rect.width() / zoom } else { known.width },
            height: if rect.height() > 0.0 { rect.height() / zoom } else { known.height },
        };
        Some(Measured { document, size, anchor: (&rect).into(), zoom })
    }

    fn pointer_down(self, edge: ResizeEdge, e: &PointerEvent) {
        if self.pull.with(Option::is_some) {
            e.prevent_default();
            e.stop_propagation();
            return;
        }
        if !e.is_primary() || e.button() != 0 {
            return;
        }
        let handle: HtmlElement = e.current();
        let Some(document) = handle.owner_document() else { return };
        let Some(window) = document.default_view() else { return };
        let Some(Measured { document, size: measured, anchor, zoom }) = self.measure(document) else { return };
        let Some(root) = document.document_element().and_then(|root| root.dyn_into::<HtmlElement>().ok()) else {
            return;
        };
        let start = self.clamp(measured, &document, Some((edge, anchor)));
        e.prevent_default();
        e.stop_propagation();
        let session = self.controller.get().begin.run();
        let offset = position_offset(edge, measured, start, zoom);
        let (start_x, start_y) = client_point(e);
        self.pull.set(Some(Pull {
            edge,
            handle: handle.clone(),
            root: root.clone(),
            document,
            pointer_id: e.pointer_id(),
            session: session.clone(),
            start_x,
            start_y,
            start,
            start_offset: offset,
            anchor,
            zoom,
            latest: start,
            latest_offset: offset,
            blur: Listener::new(&window, "blur", move |_: web::Event| self.finalize(true, true)),
        }));
        let options = self.options.get();
        let _ = root.class_list().add_1(options.resizing_class_name);
        let _ = root.style().set_property(options.cursor_property, edge.cursor());
        if handle.set_pointer_capture(e.pointer_id()).is_err() {
            self.finalize(true, false);
            return;
        }
        session.update_offset.call(offset);
        self.publish_size(start);
        self.edge.set(Some(edge));
    }

    fn pointer_move(self, e: &PointerEvent) {
        let next = self.pull.with(|pull| {
            let pull = pull.as_ref().filter(|pull| pull.pointer_id == e.pointer_id() && e.is_primary())?;
            e.prevent_default();
            e.stop_propagation();
            let (x, y) = client_point(e);
            let (delta_x, delta_y) = ((x - pull.start_x) / pull.zoom, (y - pull.start_y) / pull.zoom);
            let along = |forwards: bool, backwards: bool, delta: f64| match (forwards, backwards) {
                (true, _) => delta,
                (_, true) => -delta,
                _ => 0.0,
            };
            let requested = PaneSize {
                width: pull.start.width + along(pull.edge.has_right(), pull.edge.has_left(), delta_x),
                height: pull.start.height + along(pull.edge.has_bottom(), pull.edge.has_top(), delta_y),
            };
            let size = self.clamp(requested, &pull.document, Some((pull.edge, pull.anchor)));
            let moved = position_offset(pull.edge, pull.start, size, pull.zoom);
            let offset = PopoutResizePositionOffset {
                x: pull.start_offset.x + moved.x,
                y: pull.start_offset.y + moved.y,
            };
            Some((size, offset, pull.session.clone()))
        });
        let Some((size, offset, session)) = next else { return };
        self.pull.update(|pull| {
            if let Some(pull) = pull {
                pull.latest = size;
                pull.latest_offset = offset;
            }
        });
        session.update_offset.call(offset);
        self.publish_size(size);
    }

    fn pointer_end(self, e: &PointerEvent) {
        if !self.pull.with(|pull| pull.as_ref().is_some_and(|pull| pull.pointer_id == e.pointer_id())) {
            return;
        }
        e.prevent_default();
        e.stop_propagation();
        self.finalize(true, true);
    }

    fn reset_size_from_edge(self, edge: Option<ResizeEdge>) {
        self.finalize(true, false);
        let document = self.document();
        let options = self.options.get();
        let measured = self.measure(document.clone());
        let anchor = edge.zip(measured.as_ref().map(|measured| measured.anchor));
        let next = self.clamp(options.default_size, &document, anchor);
        if let Some(edge) = edge {
            let zoom = usable_zoom_factor(&document);
            let rendered = self.container.get().map(|it| it.get_bounding_client_rect());
            // Here only a container that has both counts.
            let before = match (measured, rendered) {
                (Some(measured), Some(rect)) if rect.width() > 0.0 && rect.height() > 0.0 => measured.size,
                _ => self.size.get(),
            };
            self.move_popout(position_offset(edge, before, next, zoom), || ());
        }
        self.publish_size(next);
        app().remove(options.storage_key);
    }

    /// Tells the popout that the size changes by `change` in one step.
    fn move_popout(self, offset: PopoutResizePositionOffset, change: impl FnOnce()) {
        let session = self.controller.get().begin.run();
        session.update_offset.call(offset);
        change();
        session.finish.call(offset);
    }

    fn key_down(self, edge: ResizeEdge, e: &KeyboardEvent) {
        let key = e.key();
        if matches!(key.as_str(), "Enter" | "Backspace" | "Delete") {
            stop(e);
            return self.reset_size_from_edge(Some(edge));
        }
        if self.pull.with(Option::is_some) {
            return;
        }
        let Some(Measured { document, size: measured, anchor, zoom }) = self.measure(self.document()) else { return };
        let is_across = edge.has_left() || edge.has_right();
        let is_down = edge.has_top() || edge.has_bottom();
        let step = if e.shift_key() { KEYBOARD_LARGE_STEP } else { KEYBOARD_STEP };
        let grown = |width: f64, height: f64| PaneSize { width: measured.width + width, height: measured.height + height };
        let towards = |is_growing: bool| if is_growing { step } else { -step };
        let requested = match key.as_str() {
            "Home" | "End" => {
                let limit = if key == "End" {
                    PaneSize { width: MAX_SAFE_INTEGER, height: MAX_SAFE_INTEGER }
                } else {
                    self.options.get().min_size
                };
                PaneSize {
                    width: if is_across { limit.width } else { measured.width },
                    height: if is_down { limit.height } else { measured.height },
                }
            }
            "ArrowLeft" if is_across => grown(towards(edge.has_left()), 0.0),
            "ArrowRight" if is_across => grown(towards(edge.has_right()), 0.0),
            "ArrowUp" if is_down => grown(0.0, towards(edge.has_top())),
            "ArrowDown" if is_down => grown(0.0, towards(edge.has_bottom())),
            _ => return,
        };
        let next = self.clamp(requested, &document, Some((edge, anchor)));
        if next == measured {
            return;
        }
        stop(e);
        self.move_popout(position_offset(edge, measured, next, zoom), || {
            self.publish_size(next);
            store(self.options.get().storage_key, next);
        });
    }
}

