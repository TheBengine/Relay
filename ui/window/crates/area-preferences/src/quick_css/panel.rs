// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssEditorPanel.tsx

//! The panel over the window, in a page of its own so that the CSS it changes cannot reach it.

use super::app_highlights::window_size;
use super::panel_layout::{
    can_dock_panel, clamp_dock_width, clamp_floating_rect, panel_layout, PanelMode, PanelRect, PanelViewport, PANEL_EDGE_PADDING, PANEL_MIN_SIZE,
};
use base::tr;
use css::QuickCssEditorPanel as styles;
use std::cell::Cell;
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::panes::{
    compute_free_resize, Corner, FloatingPaneResizeHandles, FreeResizeBounds, FreeResizeStart, Point, ResizeEdge,
};
use ui_base::focus_ring::FocusRingScope;
use ui_base::popout_window::{mount_mirrored_document, MirroredDocument, MirroredDocumentPortal, MirroredDocumentTarget};
use ui_base::theme::is_user_stylesheet;
use view::prelude::*;
use view::web::{Element, Event, HtmlIFrameElement, Window};

const FRAME_DOCUMENT: &str = "<!doctype html><html><head><meta charset=\"utf-8\"></head><body></body></html>";
const KEYBOARD_STEP: f64 = 16.0;
const KEYBOARD_LARGE_STEP: f64 = 64.0;
const DOCK_LEFT_PROPERTY: &str = "--quick-css-dock-left";
const DOCK_RIGHT_PROPERTY: &str = "--quick-css-dock-right";
const HOST_STYLES: [(&str, &str); 14] = [
    ("display", "block"),
    ("visibility", "visible"),
    ("opacity", "1"),
    ("position", "fixed"),
    ("margin", "0"),
    ("padding", "0"),
    ("border", "0"),
    ("overflow", "visible"),
    ("background", "transparent"),
    ("transform", "none"),
    ("filter", "none"),
    ("clip-path", "none"),
    ("pointer-events", "auto"),
    ("inset", "auto"),
];

/// What the header does to the panel; `None` in a window of its own.
#[derive(Clone, PartialEq)]
pub struct PanelControls {
    pub mode: PanelMode,
    pub can_dock: bool,
    pub start_move: Callback<PointerEvent>,
    pub move_by: Callback<(f64, f64)>,
}
pub static PANEL_CONTROLS: Context<Option<PanelControls>> = Context::new(|| None);

/// Of an arrow key; further with Shift.
pub fn keyboard_delta(event: &KeyboardEvent) -> Option<(f64, f64)> {
    let step = if event.shift_key() { KEYBOARD_LARGE_STEP } else { KEYBOARD_STEP };
    match event.key().as_str() {
        "ArrowLeft" => Some((-step, 0.0)),
        "ArrowRight" => Some((step, 0.0)),
        "ArrowUp" => Some((0.0, -step)),
        "ArrowDown" => Some((0.0, step)),
        _ => None,
    }
}

/// What the pointer does now, from where it started.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Interaction {
    /// `None` moves the panel.
    edge: Option<ResizeEdge>,
    start: Point,
    rect: PanelRect,
}
impl Interaction {
    fn rect_at(self, point: Point, mode: PanelMode, viewport: PanelViewport) -> PanelRect {
        let (dx, dy) = (point.x - self.start.x, point.y - self.start.y);
        let rect = self.rect;
        match (self.edge, mode) {
            (None, _) => clamp_floating_rect(PanelRect { x: rect.x + dx, y: rect.y + dy, ..rect }, viewport),
            (Some(edge), PanelMode::Floating) => {
                let bounds = FreeResizeBounds {
                    left: PANEL_EDGE_PADDING,
                    top: viewport.top + PANEL_EDGE_PADDING,
                    right: viewport.width - PANEL_EDGE_PADDING,
                    bottom: viewport.height - PANEL_EDGE_PADDING,
                };
                {
                    let Point { x: pointer_start_x, y: pointer_start_y } = self.start;
                    let start = FreeResizeStart { edge, pointer_start_x, pointer_start_y, rect };
                    compute_free_resize(&start, point.x, point.y, &bounds, PANEL_MIN_SIZE)
                }
            }
            (Some(_), PanelMode::DockLeft) => PanelRect { x: 0.0, width: clamp_dock_width(rect.width + dx, viewport), ..rect },
            (Some(_), PanelMode::DockRight) => {
                let width = clamp_dock_width(rect.width - dx, viewport);
                PanelRect { x: viewport.width - width, width, ..rect }
            }
        }
    }
}

fn read_viewport() -> PanelViewport {
    let titlebar = dom::document().query_selector("[data-native-titlebar]").ok().flatten();
    let (width, height) = window_size();
    PanelViewport { width, height, top: titlebar.map_or(0.0, |titlebar| titlebar.get_bounding_client_rect().bottom().max(0.0)) }
}
fn use_viewport() -> PanelViewport {
    let viewport = use_state(read_viewport);
    use_effect((), move || {
        let update = move || viewport.set(read_viewport());
        update();
        Listener::new(&dom::window(), "resize", move |_: Event| update())
    });
    viewport.get()
}

fn important(element: &HtmlElement, name: &str, value: &str) {
    let _ = element.style().set_property_with_priority(name, value, "important");
}
fn root_style() -> Option<view::web::CssStyleDeclaration> {
    dom::document().document_element().map(|root| root.unchecked_into::<HtmlElement>().style())
}
fn frame_window(frame: Ref<Option<HtmlElement>>) -> Option<Window> {
    frame.get()?.unchecked_into::<HtmlIFrameElement>().content_window()
}
fn commit(mode: PanelMode, rect: PanelRect) {
    if mode == PanelMode::Floating {
        panel_layout().set_floating_rect(Some(rect));
    } else {
        panel_layout().set_dock_width(rect.width);
    }
}

/// Follows the pointer in both pages until it is let go.
fn follow(
    interaction: Interaction,
    target: &MirroredDocumentTarget,
    mode: PanelMode,
    frame: Ref<Option<HtmlElement>>,
    show: impl Fn(Option<PanelRect>) + Clone + 'static,
) -> (Vec<Listener>, Cleanup) {
    let child = target.child_window.clone();
    let latest = Rc::new(Cell::new(None::<PanelRect>));
    let end = with!((latest, show) move || {
        if let Some(rect) = latest.take() {
            commit(mode, rect);
        }
        show(None);
    });
    let moved = with!((end, child) move |event: web::PointerEvent| {
        if event.buttons() & 1 == 0 {
            return end();
        }
        let mut point = Point { x: event.client_x().into(), y: event.client_y().into() };
        if event.view().as_ref() == Some(&child) {
            let rect = frame.get().map(|frame| frame.get_bounding_client_rect());
            point.x += rect.as_ref().map_or(0.0, |rect| rect.left());
            point.y += rect.as_ref().map_or(0.0, |rect| rect.top());
        }
        latest.set(Some(interaction.rect_at(point, mode, read_viewport())));
        show(latest.get());
    });
    let mut listeners = Vec::new();
    for window in [dom::window(), child] {
        // The events of the frame are of another page's class.
        listeners.push(Listener::new(&window, "pointermove", with!((moved) move |event: Event| moved(event.unchecked_into()))));
        listeners.push(Listener::new(&window, "pointerup", with!((end) move |_: Event| end())));
        listeners.push(Listener::new(&window, "pointercancel", with!((end) move |_: Event| end())));
    }
    listeners.push(Listener::new(&dom::window(), "blur", move |_: Event| end()));
    let root = target.container.owner_document().and_then(|document| document.document_element());
    let cursor = move |cursor: &str| {
        if let Some(root) = &root {
            let _ = root.unchecked_ref::<HtmlElement>().style().set_property("cursor", cursor);
        }
    };
    cursor(if interaction.edge.is_none() { "grabbing" } else { "" });
    (listeners, Cleanup::new(move || cursor("")))
}

#[component]
pub fn QuickCssEditorPanel(children: Node) -> Node {
    let host_ref = use_ref(|| None::<HtmlElement>);
    let frame_ref = use_ref(|| None::<HtmlElement>);
    let target = use_state(|| None::<MirroredDocumentTarget>);
    let mirrored = use_ref(|| None::<Rc<MirroredDocument>>);
    let interaction = use_state(|| None::<Interaction>);
    let live_rect = use_state(|| None::<PanelRect>);
    let viewport = use_viewport();
    let mode = panel_layout().mode(viewport);
    let rect = live_rect.get().unwrap_or_else(|| panel_layout().rect(viewport));
    let is_held = interaction.get().is_some();
    let animate = !is_held && !accessibility().use_reduced_motion();
    let label = tr!("Quick CSS editor");
    let portal_root = use_memo((), || {
        let root: HtmlElement = dom::document().create_element("div").expect("a div").unchecked_into();
        important(&root, "display", "contents");
        // At once: clicks are listened for where it stands when the panel is drawn into it.
        if let Some(page) = dom::document().document_element() {
            let _ = page.append_child(&root);
        }
        root
    });
    use_layout_effect((), with!((portal_root) move || move || portal_root.remove()));
    use_layout_effect(Always, move || {
        let Some(host) = host_ref.get() else { return };
        HOST_STYLES.iter().for_each(|(name, value)| important(&host, name, value));
        for (name, value) in [("left", rect.x), ("top", rect.y), ("width", rect.width), ("height", rect.height)] {
            important(&host, name, &format!("{value}px"));
        }
        let transition = if animate { "left 150ms ease, top 150ms ease, width 150ms ease, height 150ms ease" } else { "none" };
        important(&host, "transition", transition);
        if let Some(frame) = frame_ref.get() {
            important(&frame, "display", "block");
            important(&frame, "visibility", "visible");
            important(&frame, "pointer-events", if is_held { "none" } else { "auto" });
        }
    });
    use_layout_effect((), move || {
        let host = host_ref.get()?;
        let _ = host.show_popover();
        Some(move || if host.matches(":popover-open").unwrap_or(false) { let _ = host.hide_popover(); })
    });
    use_effect((mode, rect.width.to_bits()), move || {
        let Some(style) = root_style() else { return };
        let width = |side: PanelMode| if mode == side { format!("{}px", rect.width) } else { "0px".to_owned() };
        let _ = style.set_property(DOCK_LEFT_PROPERTY, &width(PanelMode::DockLeft));
        let _ = style.set_property(DOCK_RIGHT_PROPERTY, &width(PanelMode::DockRight));
    });
    use_effect((), move || move || {
        if let Some(style) = root_style() {
            let _ = style.remove_property(DOCK_LEFT_PROPERTY);
            let _ = style.remove_property(DOCK_RIGHT_PROPERTY);
        }
        mirrored.set(None);
    });
    let loaded = with!((label) move || {
        let Some(window) = frame_window(frame_ref).filter(|_| mirrored.get().is_none()) else { return };
        if window.document().and_then(|document| document.url().ok()).as_deref() != Some("about:srcdoc") {
            return;
        }
        let exclude = Callback::new(|element: Element| is_user_stylesheet(&element));
        if let Some(page) = mount_mirrored_document(&window, &label, Some(exclude)) {
            let container = page.container.clone();
            mirrored.set(Some(Rc::new(page)));
            target.set(Some(MirroredDocumentTarget { child_window: window, container }));
        }
    });
    use_effect((interaction.get(), target.get(), mode), move || {
        let (held, target) = (interaction.get()?, target.get()?);
        let show = move |rect: Option<PanelRect>| {
            live_rect.set(rect);
            if rect.is_none() {
                interaction.set(None);
            }
        };
        let (listeners, cursor) = follow(held, &target, mode, frame_ref, show);
        // The last of them is running when it ends.
        Some((cursor, Cleanup::new(move || view::queue_microtask(move || drop(listeners)))))
    });

    let start_move = move |event: PointerEvent| {
        if event.button() != 0 || mode != PanelMode::Floating {
            return;
        }
        let frame = frame_ref.get().map(|frame| frame.get_bounding_client_rect());
        event.prevent_default();
        let x = f64::from(event.client_x()) + frame.as_ref().map_or(0.0, |frame| frame.left());
        let y = f64::from(event.client_y()) + frame.as_ref().map_or(0.0, |frame| frame.top());
        interaction.set(Some(Interaction { edge: None, start: Point { x, y }, rect }));
    };
    let start_resize = move |(edge, event): (ResizeEdge, PointerEvent)| {
        if event.button() == 0 {
            event.prevent_default();
            event.stop_propagation();
            let start = Point { x: event.client_x().into(), y: event.client_y().into() };
            interaction.set(Some(Interaction { edge: Some(edge), start, rect }));
        }
    };
    let move_by = move |(dx, dy): (f64, f64)| {
        if mode == PanelMode::Floating {
            let moved = PanelRect { x: rect.x + dx, y: rect.y + dy, ..rect };
            panel_layout().set_floating_rect(Some(clamp_floating_rect(moved, read_viewport())));
        }
    };
    let grip_key_down = move |event: KeyboardEvent| {
        let Some((dx, dy)) = keyboard_delta(&event) else { return };
        event.prevent_default();
        let viewport = read_viewport();
        let wider = if mode == PanelMode::DockRight { -dx } else { dx };
        let rect = PanelRect { width: rect.width + wider, height: rect.height + dy, ..rect };
        if mode == PanelMode::Floating {
            commit(mode, clamp_floating_rect(rect, viewport));
        } else {
            panel_layout().set_dock_width(clamp_dock_width(rect.width, viewport));
        }
    };
    let controls = PanelControls {
        mode,
        can_dock: can_dock_panel(viewport),
        start_move: Callback::new(start_move),
        move_by: Callback::new(move_by),
    };
    let resize_label = tr!("Resize the editor");
    let handles = if mode == PanelMode::Floating {
        let at_right = rect.x > viewport.width / 2.0 - rect.width / 2.0;
        jsx! {
            <FloatingPaneResizeHandles label={resize_label} onResizeStart={start_resize} onGripKeyDown={grip_key_down}
                gripCorner={if at_right { Corner::BottomLeft } else { Corner::BottomRight }}
                onGripDoubleClick={|_: MouseEvent| panel_layout().set_floating_rect(None)} />
        }
    } else {
        let edge = if mode == PanelMode::DockLeft { ResizeEdge::Right } else { ResizeEdge::Left };
        jsx! {
            <button type="button" aria-label={resize_label} className={styles::dockHandle} data-edge={edge.as_str()}
                onPointerDown={move |event: PointerEvent| start_resize((edge, event))} onKeyDown={grip_key_down}
                data-flx="theme-settings.quick-css-editor-panel.dock-handle" />
        }
    };
    let capture = interaction.get().map(|held| jsx! {
        <div className={styles::captureLayer} data-cursor={held.edge.map_or("move", ResizeEdge::as_str)}
            data-flx="theme-settings.quick-css-editor-panel.capture-layer" />
    });
    let panel = jsx! {
        <div ref={host_ref} popover="manual" className={styles::host} data-quick-css-panel="" data-mode={mode.as_str()}
            data-flx="theme-settings.quick-css-editor-panel.host">
            <FocusRingScope containerRef={host_ref}>
                <iframe ref={frame_ref} title={label} srcDoc={FRAME_DOCUMENT} onLoad={loaded} className={styles::frame}
                    data-flx="theme-settings.quick-css-editor-panel.frame" />
                {capture}
                {handles}
            </FocusRingScope>
            {target.get().map(|target| jsx! {
                <MirroredDocumentPortal target={target}>{PANEL_CONTROLS.provide(Some(controls), children)}</MirroredDocumentPortal>
            })}
        </div>
    };
    portal(panel, &portal_root)
}
