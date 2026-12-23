// SPDX-License-Identifier: AGPL-3.0-or-later

//! The search field on the page, held by a component that keeps its value.

use crate::from_js::{bool_of, get, object};
use crate::{show, told};
use editor::core::wide::Wide;
use editor::search::lexical_search_input::{LexicalSearchInput, LexicalSearchInputHandle};
use editor::search::search_editor_model::SearchSelectionDirection;
use editor::search::search_token_node::{SearchChip, SearchChipRole, SearchTokenizer};
use js_sys::Array;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    /// `tokenize` of the present window.
    fn tokenize(query: &JsValue) -> JsValue;
}

thread_local! {
    static HANDLE: RefCell<Option<LexicalSearchInputHandle>> = const { RefCell::new(None) };
    static STATE: Cell<Option<(State<Wide>, State<bool>)>> = const { Cell::new(None) };
}

fn chips(query: &Wide) -> Vec<SearchChip> {
    let found: Array = get(&tokenize(&query.js().into()), "chips").unchecked_into();
    let number = |chip: &JsValue, name: &str| get(chip, name).as_f64().map_or(0, |number| number as i32);
    let chip = |chip: JsValue| SearchChip {
        role: match get(&chip, "role").as_string().as_deref() {
            Some("key") => SearchChipRole::Key,
            Some("value") => SearchChipRole::Value,
            _ => SearchChipRole::UnappliedValue,
        },
        exclude: bool_of(&chip, "exclude") == Some(true),
        start: number(&chip, "start"),
        end: number(&chip, "end"),
        mutable: bool_of(&chip, "mutable") == Some(true),
    };
    found.iter().map(chip).collect()
}

#[component]
fn SearchPage(initial_value: Wide) -> Node {
    let (value, open) = (use_state(|| initial_value), use_state(|| false));
    STATE.set(Some((value, open)));
    told("value", &value.get().js().into());
    let log = |what: &'static str| move || told("log", &what.into());
    let tokenizer: SearchTokenizer = Rc::new(chips);
    jsx! {
        <LexicalSearchInput
            value={value.get()}
            placeholder="Search"
            isAutocompleteOpen={open.get()}
            tokenize={tokenizer}
            inputRef={|input| HANDLE.with(|handle| drop(handle.replace(input)))}
            onValueChange={move |next: Wide| {
                told("log", &Wide::from("value ").concat(&next).js().into());
                value.set(next);
            }}
            onKeyDown={|event: KeyboardEvent| {
                if event.key() == "Enter" {
                    told("log", &format!("enter {}", event.default_prevented()).into());
                }
            }}
            onFocus={log("focus")}
            onBlur={log("blur")}
            onMouseDown={log("down")}
            ariaProps={Attrs::new().set("aria-expanded", if open.get() { "true" } else { "false" })}
        />
    }
}

#[wasm_bindgen]
pub fn draw_search(value: &str) {
    show(jsx! { <SearchPage initialValue={Wide::from(value)} /> });
}
#[wasm_bindgen]
pub fn set_search_value(next: &str) {
    if let Some((value, _)) = STATE.get() {
        value.set(next.into());
    }
}
#[wasm_bindgen]
pub fn set_search_open(next: bool) {
    if let Some((_, open)) = STATE.get() {
        open.set(next);
    }
}

fn input() -> LexicalSearchInputHandle {
    HANDLE.with_borrow(Clone::clone).expect("the field is shown")
}
#[wasm_bindgen]
pub fn search_focus() {
    input().focus();
}
#[wasm_bindgen]
pub fn search_blur() {
    input().blur();
}
#[wasm_bindgen]
pub fn search_select() {
    input().select();
}
#[wasm_bindgen]
pub fn search_set_range(start: i32, end: i32, direction: &str) {
    let direction = match direction {
        "forward" => SearchSelectionDirection::Forward,
        "backward" => SearchSelectionDirection::Backward,
        _ => SearchSelectionDirection::None,
    };
    input().set_selection_range(start, end, direction);
}
#[wasm_bindgen]
pub fn search_selection() -> JsValue {
    let range = input().selection();
    let direction = match range.direction {
        SearchSelectionDirection::Forward => "forward",
        SearchSelectionDirection::Backward => "backward",
        SearchSelectionDirection::None => "none",
    };
    object(&[("start", range.start.into()), ("end", range.end.into()), ("direction", direction.into())])
}
#[wasm_bindgen]
pub fn search_value() -> JsValue {
    input().value().js().into()
}
