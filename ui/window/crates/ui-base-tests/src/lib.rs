// SPDX-License-Identifier: AGPL-3.0-or-later

//! Small pages that `run/*.mjs` drives in a real browser: does `ui-base`
//! behave like the libraries and hooks it replaces? `scripts/test-ui-base.sh [area]`.
//! One file here and one in `run/` per area; `show` finds a page by its name.

mod dragging;
mod look;
mod moving;
mod placing;
mod scrolling;

use std::cell::RefCell;
use view::prelude::*;
use view::Root;
use wasm_bindgen::prelude::*;

thread_local! {
    static LOG: RefCell<Vec<String>> = RefCell::default();
    static ROOTS: RefCell<Vec<Root>> = RefCell::default();
}
#[allow(dead_code)]
pub(crate) fn log(text: impl Into<String>) {
    LOG.with_borrow_mut(|log| log.push(text.into()));
}
#[wasm_bindgen]
pub fn take_log() -> String {
    LOG.take().join(" ")
}

#[wasm_bindgen]
pub fn show(name: &str, element: web::Element) {
    let pages: [fn(&str) -> Option<Node>; 5] =
        [moving::page, placing::page, scrolling::page, dragging::page, look::page];
    let node = pages
        .iter()
        .find_map(|page| page(name))
        .unwrap_or_else(|| panic!("no page is called {name}"));
    let root = Root::new(&element);
    root.render(node);
    ROOTS.with_borrow_mut(|roots| roots.push(root));
}
#[wasm_bindgen]
pub fn clear() {
    ROOTS.take().into_iter().for_each(Root::unmount);
}
