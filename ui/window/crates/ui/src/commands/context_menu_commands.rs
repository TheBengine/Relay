// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/commands/ContextMenuCommands.ts

use crate::state::context_menu::{context_menu, ContextMenu, ContextMenuConfig, MenuAlign};
use std::cell::Cell;
use view::prelude::*;
use view::Ev;

const OFFSET: f64 = 4.0;
const GUTTER: f64 = 8.0;

/// What a menu shows: `|| jsx! { .. }`, or `|on_close: Callback| jsx! { .. }` where an item needs to close it.
pub trait IntoMenu<Marker> {
    fn into_menu(self) -> Callback<Callback, Node>;
}
impl<F: Fn() -> Node + 'static> IntoMenu<()> for F {
    fn into_menu(self) -> Callback<Callback, Node> {
        Callback::new(move |_| self())
    }
}
impl<F: Fn(Callback) -> Node + 'static> IntoMenu<Callback> for F {
    fn into_menu(self) -> Callback<Callback, Node> {
        Callback::new(self)
    }
}

pub fn close() {
    context_menu().close();
}

fn centre_of(element: &web::Element) -> (f64, f64) {
    let rect = element.get_bounding_client_rect();
    (rect.left() + rect.width() / 2.0, rect.top() + rect.height() / 2.0)
}

/// The element the menu belongs to: a drawing stands for the control around it.
fn anchor_of<T: JsCast>(event: &Ev<T>) -> Option<HtmlElement> {
    let find = |element: web::Element| match element.dyn_into::<HtmlElement>() {
        Ok(element) => Some(element),
        Err(element) => element
            .closest("button,[role=\"button\"],a,[data-contextmenu-anchor=\"true\"]")
            .ok()
            .flatten()
            .and_then(|around| around.dyn_into().ok()),
    };
    find(event.current_target()).or_else(|| event.target_element().and_then(find))
}

fn take<T: JsCast>(event: &Ev<T>) {
    event.prevent_default();
    event.stop_propagation();
}

fn open(point: (f64, f64), render: Callback<Callback, Node>, config: ContextMenuConfig, target: Option<HtmlElement>) {
    thread_local!(static LAST: Cell<u64> = const { Cell::new(0) });
    let id = LAST.replace(LAST.get() + 1);
    let id = format!("context-menu-{id}").into();
    context_menu().open(ContextMenu { id, x: point.0, y: point.1, target, render, config });
}

/// `config` first, then what the command would have.
fn follow(config: ContextMenuConfig, align: MenuAlign) -> ContextMenuConfig {
    ContextMenuConfig {
        align: config.align.or(Some(align)),
        track_dynamic_position: config.track_dynamic_position.or(Some(true)),
        ..config
    }
}

pub fn open_at_point<M>(x: f64, y: f64, render: impl IntoMenu<M>, config: ContextMenuConfig) {
    open((x, y), render.into_menu(), config, None);
}

/// At `point`, else in the middle of the element; it follows the element.
pub fn open_for_element<M>(
    element: &HtmlElement,
    render: impl IntoMenu<M>,
    point: Option<(f64, f64)>,
    config: ContextMenuConfig,
) {
    let align = config.align.unwrap_or_default();
    let point = point.unwrap_or_else(|| centre_of(element));
    open(point, render.into_menu(), follow(config, align), Some(element.clone()));
}

pub fn open_from_event<M>(event: &MouseEvent, render: impl IntoMenu<M>, config: ContextMenuConfig) {
    take(event);
    open_at_pointer(event, anchor_of(event), render.into_menu(), config);
}

fn open_at_pointer(
    event: &web::MouseEvent,
    anchor: Option<HtmlElement>,
    render: Callback<Callback, Node>,
    config: ContextMenuConfig,
) {
    let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
    // From the keyboard there is no place.
    let by_key = x == 0.0 && y == 0.0 && event.detail() == 0 && event.button() == 0;
    let point = match &anchor {
        _ if !by_key => (x + 2.0, y + 2.0),
        Some(anchor) => {
            let (x, y) = centre_of(anchor);
            (x + 2.0, y + 2.0)
        }
        None => (0.0, 0.0),
    };
    open(point, render, config, anchor);
}

fn open_beside<T: JsCast>(
    event: &Ev<T>,
    render: Callback<Callback, Node>,
    config: ContextMenuConfig,
    align: MenuAlign,
    point: impl FnOnce(web::DomRect) -> (f64, f64),
) {
    take(event);
    if let Some(anchor) = anchor_of(event) {
        open(point(anchor.get_bounding_client_rect()), render, follow(config, align), Some(anchor));
    } else if let Some(mouse) = event.native().dyn_ref::<web::MouseEvent>() {
        open_at_pointer(mouse, None, render, config);
    } else {
        open((0.0, 0.0), render, config, None);
    }
}

pub fn open_from_element_bottom_right<M>(event: &MouseEvent, render: impl IntoMenu<M>, config: ContextMenuConfig) {
    open_beside(event, render.into_menu(), config, MenuAlign::TopRight, |rect| (rect.right(), rect.bottom() + 4.0));
}

/// `gutter`: how far above, 8 unless given.
pub fn open_above_element_bottom_right<M>(
    event: &MouseEvent,
    render: impl IntoMenu<M>,
    gutter: Option<f64>,
    config: ContextMenuConfig,
) {
    let gutter = gutter.unwrap_or(GUTTER);
    open_beside(event, render.into_menu(), config, MenuAlign::BottomRight, |rect| (rect.right(), rect.top() - gutter));
}

pub fn open_above_element_bottom_left<M>(
    event: &MouseEvent,
    render: impl IntoMenu<M>,
    gutter: Option<f64>,
    config: ContextMenuConfig,
) {
    let gutter = gutter.unwrap_or(GUTTER);
    open_beside(event, render.into_menu(), config, MenuAlign::BottomLeft, |rect| (rect.left(), rect.top() - gutter));
}

/// To the left of the element; from a mouse or a key event.
pub fn open_from_element_left_start<T: JsCast, M>(
    event: &Ev<T>,
    render: impl IntoMenu<M>,
    gutter: Option<f64>,
    config: ContextMenuConfig,
) {
    let gutter = gutter.unwrap_or(GUTTER);
    open_beside(event, render.into_menu(), config, MenuAlign::TopRight, |rect| (rect.left() - gutter, rect.top() - OFFSET));
}
