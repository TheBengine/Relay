// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useTextOverflow.ts

use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OverflowAxis {
    #[default]
    Horizontal,
    Vertical,
    Both,
}

fn is_overflowing(element: &HtmlElement, axis: OverflowAxis) -> bool {
    (axis != OverflowAxis::Vertical && element.scroll_width() - element.client_width() > 1)
        || (axis != OverflowAxis::Horizontal && element.scroll_height() - element.client_height() > 1)
}

pub fn use_element_overflow(element: Option<HtmlElement>, axis: OverflowAxis) -> bool {
    let overflowing = use_state(|| false);
    let frame = use_ref(|| None::<Frame>);
    use_effect((element.clone(), axis), move || {
        let Some(element) = element else {
            overflowing.set(false);
            return None;
        };
        let schedule_check = with!((element) move || {
            if frame.with(Option::is_some) {
                return;
            }
            let element = element.clone();
            frame.set(Some(Frame::next(move |_| {
                ui_base::utils::later(frame.take());
                overflowing.set(is_overflowing(&element, axis));
            })));
        });
        schedule_check();
        let watch = ResizeWatch::new(&[&element], move |_| schedule_check());
        Some(move || {
            drop(watch);
            frame.set(None);
        })
    });
    overflowing.get()
}
