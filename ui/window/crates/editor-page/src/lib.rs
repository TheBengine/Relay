// SPDX-License-Identifier: AGPL-3.0-or-later

//! The text field alone on a page, called like the present window's own in `oracle/entry.tsx`.
//! `drive.mjs` gives both the same keys and compares them.

mod from_js;
mod search;

use editor::composer::composer_handle::ComposerHandle;
use editor::composer::composer_insert_payload::ComposerInsertPayload;
use editor::composer::composer_offsets::ComposerInsertSpacing;
use editor::composer::composer_serialization::ComposerProjection;
use editor::composer::composer_typeahead_plugin::*;
use editor::composer::lexical_composer_input::LexicalComposerInput;
use editor::composer::nodes::pills::{ComposerPills, CustomEmojiPill, MentionPill, StandardEmojiPill, COMPOSER_PILLS};
use editor::composer::slash_slot_plugin::SlotResolvers;
use editor::core::wide::Wide;
use from_js::{bool_of, get, object, options, payload, spacing, wide};
use js_sys::Array;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    /// Where the page keeps what the field said: `window.told(name, value)`.
    fn told(name: &str, value: &JsValue);
}

thread_local! {
    static ROOT: RefCell<Option<view::Root>> = const { RefCell::new(None) };
    static HANDLE: RefCell<Option<Ref<Option<ComposerHandle>>>> = const { RefCell::new(None) };
}

fn changed(now: ComposerProjection) {
    let segments = now.segments.iter().map(|segment| {
        object(&[
            ("type", segment.kind.as_str().into()),
            ("id", (&*segment.id).into()),
            ("displayText", segment.display_text.js().into()),
            ("actualText", segment.actual_text.js().into()),
            ("start", segment.start.into()),
            ("end", segment.end.into()),
        ])
    });
    let value = object(&[
        ("display", now.display.js().into()),
        ("segments", segments.collect::<Array>().into()),
        ("wire", now.wire.js().into()),
    ]);
    told("value", &value);
}

fn emoji(name: String) -> Option<ComposerInsertPayload> {
    match name.as_str() {
        "smile" => Some(ComposerInsertPayload::StandardEmoji {
            name: "smile".into(),
            surrogate: "😄".into(),
            url: None,
            display: ":smile:".into(),
        }),
        "troll" => Some(ComposerInsertPayload::CustomEmoji {
            emoji_id: "99".into(),
            animated: false,
            display: ":troll:".into(),
            wire: "<:troll:99>".into(),
        }),
        _ => None,
    }
}

fn pills() -> ComposerPills {
    ComposerPills {
        mention: Some(Callback::new(|pill: MentionPill| jsx! {
            <span className="mention" contentEditable="false" data-lexical-mention-type={pill.mention_type.as_str()}>
                {pill.display}
            </span>
        })),
        standard_emoji: Some(Callback::new(|pill: StandardEmojiPill| jsx! {
            <span className="emoji" contentEditable="false" aria-label={pill.display}>{pill.surrogate}</span>
        })),
        custom_emoji: Some(Callback::new(|pill: CustomEmojiPill| jsx! {
            <span className="custom" contentEditable="false" aria-label={pill.display}>{pill.emoji_id.to_string()}</span>
        })),
    }
}

/// What is suggested: from a list of three names, or of two for a command's argument.
#[derive(Clone, PartialEq, Default)]
struct Found {
    slot: bool,
    start: i32,
    end: i32,
    options: Rc<Vec<&'static str>>,
}

fn suggest(handle: &ComposerHandle) -> Found {
    let starting = |names: &[&'static str], with: &str| {
        Rc::new(names.iter().copied().filter(|name| name.starts_with(with)).collect::<Vec<_>>())
    };
    if let Some(slot) = handle.active_slot_autocomplete_context() {
        return Found { slot: true, options: starting(&["one", "two"], &slot.query.text()), ..Found::default() };
    }
    let before = handle.text_up_to_cursor();
    let word = before.text();
    let word = word.rsplit(char::is_whitespace).next().unwrap_or_default();
    match word.strip_prefix(['@', ':', '#']) {
        Some(name) if name.chars().all(|c| c.is_ascii_lowercase()) => Found {
            slot: false,
            start: before.len() - word.len() as i32,
            end: before.len(),
            options: starting(&["mira", "mikkel", "bob"], name),
        },
        _ => Found::default(),
    }
}

fn menu(options: &[&'static str], shown: &SuggestionMenu) -> Node {
    let row = |(index, name): (usize, &&'static str)| {
        let (point, choose) = (shown.set_selected_index.clone(), shown.on_select.clone());
        jsx! {
            <li
                key={index.to_string()}
                id={get_autocomplete_option_id("list", index)}
                aria-selected={if index == shown.selected_index { "true" } else { "false" }}
                onMouseEnter={move || point.call(index)}
                onMouseDown={|event: MouseEvent| event.prevent_default()}
                onClick={move || choose.call(index)}
            >
                {*name}
            </li>
        }
    };
    let rows: Vec<Node> = options.iter().enumerate().map(row).collect();
    jsx! { <ul id="list" data-offset={shown.main_axis_offset.map(|offset| offset.to_string())}>{rows}</ul> }
}

#[component]
fn Page(options: JsValue, plain_text: bool) -> Node {
    let handle = use_ref(|| None::<ComposerHandle>);
    HANDLE.with(|kept| kept.replace(Some(handle)));
    let (is, text) = (|name: &str| bool_of(&options, name), |name: &str| get(&options, name).as_string());
    let resolvers = SlotResolvers {
        resolve_user: Some(Callback::new(|query: String| (query.to_lowercase() == "@mira").then(|| "7".into()))),
        resolve_channel: Some(Callback::new(|_| None)),
        resolve_role: Some(Callback::new(|_| None)),
    };
    let emojis = is("emojis") == Some(true);
    let (suggests, found) = (is("suggests") == Some(true), use_state(Found::default));
    let now = found.get();
    let list = use_memo(now.options.clone(), || SuggestionList::new(now.options.clone()));
    let drawn = now.options.clone();
    let suggestions = ComposerSuggestions {
        options: list,
        enabled: !now.options.is_empty(),
        slot_menu_active: now.slot,
        listbox_id: "list".into(),
        on_select: Callback::new(move |index: usize| {
            let Some((name, handle)) = now.options.get(index).zip(handle.get()) else { return };
            told("log", &format!("select {name}").into());
            if now.slot {
                handle.apply_slot_choice(name);
            } else {
                let spacing = ComposerInsertSpacing { leading: Some(false), trailing: Some(true) };
                handle.replace_range(now.start, now.end, ComposerInsertPayload::Text { text: (*name).into() }, spacing);
            }
        }),
        menu: Callback::new(move |shown| menu(&drawn, &shown)),
    };
    COMPOSER_PILLS.provide(use_memo((), pills), jsx! {
        <LexicalComposerInput
            placeholder={text("placeholder").unwrap_or_else(|| "Message #general".into())}
            disabled={is("disabled").unwrap_or(false)}
            handleRef={handle}
            initialValue={text("initialValue").map(|text| Wide::from(text.as_str()))}
            plainText={plain_text}
            markdown={is("markdown").unwrap_or(true)}
            submitOnEnter={is("submitOnEnter").unwrap_or(true)}
            silentMessagePrefix={is("silentMessagePrefix").unwrap_or(false)}
            maxWireLength={get(&options, "maxWireLength").as_f64().map(|length| length as i32)}
            specialMentionsAllowed={is("specialMentionsAllowed").unwrap_or(true)}
            emojiShortcodeResolver={emojis.then(|| Callback::new(emoji))}
            slotResolvers={emojis.then_some(resolvers)}
            onChange={changed}
            suggestions={suggestions}
            onCursorMove={move || {
                if let Some(handle) = handle.get().filter(|_| suggests) {
                    found.set(suggest(&handle));
                }
            }}
            onEnter={|| told("log", &"enter".into())}
            onArrowUp={|| {
                told("log", &"up".into());
                false
            }}
        />
    })
}

#[wasm_bindgen]
pub fn draw(options: JsValue, plain_text: bool) {
    show(jsx! { <Page options={options} plainText={plain_text} /> });
}
fn show(page: Node) {
    if ROOT.with_borrow(Option::is_none) {
        let main = view::dom::document().query_selector("main").ok().flatten().expect("a place for the field");
        ROOT.with(|root| root.replace(Some(view::Root::new(&main))));
    }
    ROOT.with_borrow(|root| root.as_ref().expect("made above").render(page));
    view::flush_with_effects();
}
#[wasm_bindgen]
pub fn unmount() {
    if let Some(root) = ROOT.with(RefCell::take) {
        root.unmount();
    }
}

fn handle() -> ComposerHandle {
    HANDLE.with_borrow(|handle| handle.and_then(Ref::get)).expect("the field is shown")
}
#[wasm_bindgen]
pub fn focus() {
    handle().focus();
}
#[wasm_bindgen]
pub fn selection() -> JsValue {
    let range = handle().selection();
    range.map_or(JsValue::NULL, |range| object(&[("start", range.start.into()), ("end", range.end.into())]))
}
#[wasm_bindgen]
pub fn text_up_to_cursor() -> JsValue {
    handle().text_up_to_cursor().js().into()
}
#[wasm_bindgen]
pub fn display_value() -> JsValue {
    handle().projection().display.js().into()
}
#[wasm_bindgen]
pub fn replace_range(start: i32, end: i32, inserted: JsValue, around: JsValue) {
    handle().replace_range(start, end, payload(&inserted), spacing(&around));
}
#[wasm_bindgen]
pub fn insert_slash_command(name: &str, list: JsValue, start: i32, end: i32) {
    handle().insert_slash_command(name, options(&list), start, end);
}
#[wasm_bindgen]
pub fn wrap_selection(mark: String) {
    let mark: &'static str = String::leak(mark);
    handle().wrap_selection(mark, mark);
}
#[wasm_bindgen]
pub fn hydrate(display: JsValue) {
    handle().hydrate(wide(&display), Vec::new());
}
#[wasm_bindgen]
pub fn clear() {
    handle().clear();
}

#[wasm_bindgen(start)]
fn start() {
    view::dom::show_panics();
}
