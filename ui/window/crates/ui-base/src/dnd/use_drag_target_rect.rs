// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/useDragTargetRect.ts

use view::prelude::*;
use view::web::DomRect;

/// Measures an element at most once in a frame, for `hover`: `let rect = use_drag_target_rect(node); ... rect.get()`.
pub struct DragTargetRect<E> {
    target: Ref<Option<E>>,
    cached: Ref<Option<DomRect>>,
    clear: Ref<Option<Frame>>,
}
impl<E> Clone for DragTargetRect<E> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<E> Copy for DragTargetRect<E> {}

impl<E: AsRef<web::Element> + Clone + 'static> DragTargetRect<E> {
    pub fn get(self) -> Option<DomRect> {
        let node = self.target.get()?;
        if let Some(rect) = self.cached.get() {
            return Some(rect);
        }
        let rect = node.as_ref().get_bounding_client_rect();
        self.cached.set(Some(rect.clone()));
        self.clear.set(Some(Frame::next(move |_| self.forget())));
        Some(rect)
    }
}
impl<E: 'static> DragTargetRect<E> {
    fn forget(self) {
        self.clear.set(None);
        self.cached.set(None);
    }
}

pub fn use_drag_target_rect<E: 'static>(target: Ref<Option<E>>) -> DragTargetRect<E> {
    let rect = DragTargetRect { target, cached: use_ref(|| None), clear: use_ref(|| None) };
    use_effect((), move || move || rect.forget());
    rect
}
