// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/dnd/useDragTargetRect.ts

use view::prelude::*;

/// Where the element stands, measured at most once for each picture drawn.
pub fn use_drag_target_rect(target: Ref<Option<HtmlElement>>) -> Callback<(), Option<web::DomRect>> {
    let cached = use_ref(|| None::<web::DomRect>);
    let clear_frame = use_ref(|| None::<Frame>);
    use_effect(target, move || {
        move || {
            clear_frame.set(None);
            cached.set(None);
        }
    });
    use_callback(target, move |()| {
        let element = target.get()?;
        if let Some(rect) = cached.get() {
            return Some(rect);
        }
        let rect = element.get_bounding_client_rect();
        cached.set(Some(rect.clone()));
        clear_frame.set(Some(Frame::next(move |_| cached.set(None))));
        Some(rect)
    })
}
