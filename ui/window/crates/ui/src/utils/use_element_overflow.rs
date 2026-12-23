// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useTextOverflow.ts

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::Element;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OverflowAxis {
    #[default]
    Horizontal,
    Vertical,
    Both,
}

fn is_overflowing(element: &Element, axis: OverflowAxis) -> bool {
    (axis != OverflowAxis::Vertical && element.scroll_width() - element.client_width() > 1)
        || (axis != OverflowAxis::Horizontal && element.scroll_height() - element.client_height() > 1)
}

/// Whether there is more in the element than it shows. Pass the element as state, so that this follows it.
pub fn use_element_overflow(element: Option<Element>, axis: OverflowAxis) -> bool {
    let is_over = use_state(|| false);
    use_effect((element.clone(), axis), move || {
        let Some(element) = element else {
            is_over.set(false);
            return None;
        };
        let frame = Rc::new(RefCell::new(None::<Frame>));
        let check = with!((element, frame) move || {
            let mut waiting = frame.borrow_mut();
            if waiting.is_none() {
                *waiting = Some(Frame::next(with!((element, frame) move |_| {
                    ui_base::utils::later(frame.take());
                    is_over.set(is_overflowing(&element, axis));
                })));
            }
        });
        check();
        let watch = ResizeWatch::new(&[&element], move |_| check());
        Some(move || {
            drop(watch);
            drop(frame.take());
        })
    });
    is_over.get()
}
