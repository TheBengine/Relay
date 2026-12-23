// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Rust controls, each shown alone, under the same names as the present
//! window's own in `gallery/original/scenes`. `gallery/run.sh` compares them.

mod actions;
mod avatars;
mod button;
mod color_picker;
mod combobox;
mod controls;
mod dialogs;
mod forms;
mod forward;
mod icon_scenes;
mod list;
mod markdown;
mod media;
mod menus;
mod messages;
mod people;
mod popouts;
mod pickers;
mod page;
mod questions;
mod toasts;

use icons::{IconStyle, Weight, ICON_STYLE};
use std::cell::RefCell;
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

/// A name and what it shows; the function may use hooks.
type Scene = (&'static str, fn() -> Node);
const SCENES: &[&[Scene]] = &[
    actions::SCENES,
    avatars::SCENES,
    button::SCENES,
    color_picker::SCENES,
    combobox::SCENES,
    controls::SCENES,
    dialogs::SCENES,
    forms::SCENES,
    forward::SCENES,
    icon_scenes::SCENES,
    people::SCENES,
    popouts::SCENES,
    list::SCENES,
    menus::SCENES,
    messages::SCENES,
    pickers::SCENES,
    page::SCENES,
    questions::SCENES,
    toasts::SCENES,
];

thread_local! {
    static LOG: RefCell<Vec<String>> = RefCell::default();
    static ROOT: RefCell<Option<view::Root>> = const { RefCell::new(None) };
}

/// What a callback was given; both sides must say the same.
fn log(text: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(text.into()));
}

#[component]
fn Shown(scene: fn() -> Node) -> Node {
    scene()
}

fn all() -> impl Iterator<Item = &'static Scene> {
    SCENES.iter().copied().flatten()
}

#[wasm_bindgen]
pub fn names() -> Vec<String> {
    all().map(|(name, _)| name.to_string()).chain(markdown::names()).chain(media::names()).collect()
}
#[wasm_bindgen]
pub fn take_log() -> String {
    LOG.with(RefCell::take).join("\n")
}
#[wasm_bindgen]
pub fn show(name: &str, element: web::Element) {
    let shown = match all().find(|(known, _)| *known == name) {
        Some((_, scene)) => jsx! { <Shown scene={*scene} /> },
        None if name.starts_with("media/") || name.starts_with("viewer/") || name.starts_with("text/") || name.starts_with("poll/") => jsx! { <media::Shown name={Str::from(name.to_owned())} /> },
        None => jsx! { <markdown::Texts name={Str::from(name.to_owned())} /> },
    };
    let style = IconStyle { color: "currentColor".into(), weight: Weight::Fill, size: None };
    let root = view::Root::new(&element);
    root.render(ICON_STYLE.provide(style, shown));
    view::flush_with_effects();
    ROOT.with(|kept| kept.replace(Some(root)));
}
#[wasm_bindgen]
pub fn clear() {
    if let Some(root) = ROOT.with(RefCell::take) {
        root.unmount();
    }
}
#[wasm_bindgen(start)]
fn start() {
    dom::show_panics();
}
