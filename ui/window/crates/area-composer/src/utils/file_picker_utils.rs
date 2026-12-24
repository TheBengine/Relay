// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/FilePickerUtils.ts

use state::messaging::upload::LocalFile;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen::JsCast;

/// `done` hears the files, none when the person chose nothing.
pub fn open_file_picker(multiple: bool, accept: Option<&str>, done: impl FnOnce(Vec<LocalFile>) + 'static) {
    let Some(input) = dom::document().create_element("input").ok().and_then(|it| it.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    input.set_type("file");
    input.set_multiple(multiple);
    if let Some(accept) = accept {
        input.set_accept(accept);
    }
    let _ = input.set_attribute("style", "position: fixed; left: -9999px; opacity: 0; pointer-events: none;");
    if let Some(body) = dom::document().body() {
        let _ = body.append_child(&input);
    }
    let listening: Rc<RefCell<Vec<Listener>>> = Rc::default();
    let answer = Rc::new(RefCell::new(Some((done, listening.clone()))));
    let finish = with!((input) move || {
        let Some((done, listening)) = answer.borrow_mut().take() else { return };
        input.remove();
        done(input.files().map(|files| LocalFile::list(&files)).unwrap_or_default());
        // A listener may not go while it runs.
        view::queue_microtask(move || listening.borrow_mut().clear());
    });
    let on = |kind: &'static str| Listener::new(&input, kind, with!((finish) move |_: web_sys::Event| finish()));
    let both = vec![on("change"), on("cancel")];
    *listening.borrow_mut() = both;
    input.click();
}
