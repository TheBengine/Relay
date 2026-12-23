// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16

//! The hooks that tie sources and targets to components.

mod collector;
mod monitors;
mod provider;
mod source_connector;
mod target_connector;
mod use_drag;
mod use_drag_layer;
mod use_drop;

pub use monitors::{DragSourceMonitor, DropTargetMonitor};
pub use provider::{use_drag_drop_manager, DndProvider};
pub use source_connector::ConnectDragPreview;
pub use use_drag::{use_drag, DragSpec};
pub use use_drag_layer::use_drag_layer;
pub use use_drop::{use_drop, DropSpec, IntoDropResult};

use std::rc::Rc;
use view::prelude::*;

/// Takes the element to drag or to drop on: `ref={drag_ref}`, or
/// `drag_ref.call(node)` inside another ref callback.
pub type ConnectNode = Callback<Option<web::Element>>;

/// Equal when it is the same object, like a dependency in JavaScript.
pub(super) struct Same<T: ?Sized>(pub Rc<T>);
impl<T: ?Sized> Clone for Same<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T: ?Sized> PartialEq for Same<T> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Rc::as_ptr(&self.0), Rc::as_ptr(&other.0))
    }
}
impl<T: ?Sized> std::ops::Deref for Same<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
