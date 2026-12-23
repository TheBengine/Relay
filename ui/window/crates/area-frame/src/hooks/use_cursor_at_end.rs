// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useCursorAtEnd.ts

use base::text::utf16_len;
use view::prelude::*;

fn place_cursor_at_end(element: &web::Element) {
    if dom::document().active_element().as_ref() != Some(element) {
        return;
    }
    if let Some(input) = element.dyn_ref::<web::HtmlInputElement>() {
        let length = utf16_len(&input.value()) as u32;
        let _ = input.set_selection_range(length, length);
    } else if let Some(area) = element.dyn_ref::<web::HtmlTextAreaElement>() {
        let length = utf16_len(&area.value()) as u32;
        let _ = area.set_selection_range(length, length);
    }
}

struct Watched {
    element: web::Element,
    _listener: Listener,
}

/// A `ref` for an `<input>` or `<textarea>`: whenever it gets the focus, the cursor goes to the end.
pub fn use_cursor_at_end() -> Callback<Option<web::Element>> {
    let watched = use_ref(|| None::<Watched>);
    let frame = use_ref(|| None::<Frame>);
    use_callback((), move |element: Option<web::Element>| {
        if watched.with(|watched| watched.as_ref().map(|watched| &watched.element) == element.as_ref()) {
            return;
        }
        watched.set(None);
        frame.set(None);
        let Some(element) = element else { return };
        let schedule = with!((element) move || {
            frame.set(Some(Frame::next(with!((element) move |_| place_cursor_at_end(&element)))));
        });
        let listener = Listener::new(&element, "focus", with!((schedule) move |_: web::Event| schedule()));
        schedule();
        watched.set(Some(Watched { element, _listener: listener }));
    })
}
