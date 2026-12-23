// SPDX-License-Identifier: AGPL-3.0-or-later
// From dnd-core 16: interfaces.ts

//! What is dragged now, from where, over what. Knows nothing of the page:
//! a [`Backend`] tells it what the user does.

mod actions;
mod manager;
mod monitor;
mod registry;
mod store;

pub use actions::{BeginDragOptions, DragDropActions};
pub use manager::{BackendFactory, DragDropManager};
pub use monitor::{DragDropMonitor, Subscription};
pub use registry::HandlerRegistry;

use std::any::Any;
use std::fmt;
use std::rc::Rc;
use view::web::Element;

/// What a source is and a target accepts, `"guild-item"` for example.
pub type ItemType = &'static str;
/// What is dragged. Two drags of the same source may hand out the same one.
pub type Item = Rc<dyn Any>;

/// The number of a source or target, `S4` or `T5` as in react-dnd.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HandlerId {
    role: Role,
    number: u32,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Role {
    Source,
    Target,
}
impl fmt::Display for HandlerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", if self.role == Role::Source { 'S' } else { 'T' }, self.number)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct XYCoord {
    pub x: f64,
    pub y: f64,
}

/// What the targets answered to the drop.
#[derive(Clone, Default)]
pub struct DropResult {
    /// `"move"` or `"copy"`; not said when dropped with the keyboard.
    pub drop_effect: Option<&'static str>,
    pub value: Option<Rc<dyn Any>>,
}

pub trait DragSource {
    /// `None` calls the drag off.
    fn begin_drag(&self, monitor: &DragDropMonitor, id: HandlerId) -> Option<Item>;
    fn can_drag(&self, monitor: &DragDropMonitor, id: HandlerId) -> bool;
    fn is_dragging(&self, monitor: &DragDropMonitor, id: HandlerId) -> bool;
    fn end_drag(&self, monitor: &DragDropMonitor, id: HandlerId);
}

pub trait DropTarget {
    fn can_drop(&self, monitor: &DragDropMonitor, id: HandlerId) -> bool;
    fn hover(&self, monitor: &DragDropMonitor, id: HandlerId);
    /// `drop` of react-dnd.
    fn dropped(&self, monitor: &DragDropMonitor, id: HandlerId) -> Option<Rc<dyn Any>>;
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DragSourceOptions {
    pub drop_effect: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DragPreviewOptions {
    /// The source counts as dragged at once, not only after the browser has taken its picture.
    pub capture_dragging_state: bool,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub offset_x: Option<f64>,
    pub offset_y: Option<f64>,
}
impl Default for DragPreviewOptions {
    fn default() -> Self {
        Self { capture_dragging_state: false, anchor_x: 0.5, anchor_y: 0.5, offset_x: None, offset_y: None }
    }
}

pub type Unsubscribe = Box<dyn FnOnce()>;

/// Turns what the user does into calls of [`DragDropActions`].
/// It keeps the monitor and the actions, never the manager, which keeps it.
pub trait Backend {
    fn setup(&self) -> Outcome;
    fn teardown(&self) -> Outcome;
    fn connect_drag_source(&self, id: HandlerId, node: &Element, options: Option<&DragSourceOptions>) -> Unsubscribe;
    fn connect_drag_preview(&self, id: HandlerId, node: &Element, options: Option<&DragPreviewOptions>)
        -> Unsubscribe;
    fn connect_drop_target(&self, id: HandlerId, node: &Element) -> Unsubscribe;
}

/// Where react-dnd throws, the rest of the handler does not run and the
/// console says why; a panic would stop the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Violation(pub &'static str);
pub type Outcome<T = ()> = Result<T, Violation>;

/// For the outermost caller, where the browser would report the exception.
pub(super) fn report(outcome: Outcome) {
    if let Err(Violation(what)) = outcome {
        view::web::console::error_1(&format!("dnd: {what}").into());
    }
}
