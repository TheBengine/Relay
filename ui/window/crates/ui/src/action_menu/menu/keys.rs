// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/floating-ui-react/hooks/{useListNavigation,useTypeahead}

use super::focus;
use super::state::{is_rtl, MenuRef};
use std::cell::{Cell, RefCell};
use view::prelude::*;

const TYPING_ENDS_MS: i32 = 500;

/// How the highlight last moved.
pub struct Moving {
    /// By the pointer; then nothing scrolls.
    pub by_pointer: Cell<bool>,
    /// The focus follows at once instead of with the next frame.
    pub at_once: Cell<bool>,
    /// The first item gets the highlight as soon as the menu is there.
    pub start_at_first: Cell<bool>,
    scroll: RefCell<Option<Frame>>,
}
impl Default for Moving {
    fn default() -> Self {
        Self {
            by_pointer: Cell::new(true),
            at_once: Cell::default(),
            start_at_first: Cell::default(),
            scroll: RefCell::default(),
        }
    }
}
impl Moving {
    pub fn closed(&self) {
        self.at_once.set(false);
        self.start_at_first.set(false);
        self.scroll.take();
    }
}

fn is_there(item: &HtmlElement) -> bool {
    focus::is_visible(item) && item.matches(":disabled") != Ok(true)
}
fn is_enabled(item: &HtmlElement) -> bool {
    is_there(item) && item.get_attribute("aria-disabled").as_deref() != Some("true")
}
pub fn first_enabled(menu: &MenuRef) -> Option<usize> {
    menu.elements().iter().position(is_enabled)
}

/// The next item that can be reached, and whether the list started over.
fn next_item(items: &[HtmlElement], from: Option<usize>, down: bool) -> (Option<usize>, bool) {
    let count = items.len();
    let mut at = from;
    let mut wrapped = false;
    for _ in 0..count {
        let next = match at {
            Some(at) if down => at + 1,
            Some(at) => at.wrapping_sub(1),
            None if down => 0,
            None => count,
        };
        let next = if next < count {
            next
        } else {
            wrapped = true;
            if down { 0 } else { count - 1 }
        };
        at = Some(next);
        if items.get(next).is_some_and(is_there) {
            return (at, wrapped);
        }
    }
    (from, wrapped)
}

/// Brings the focus to the highlighted item.
pub fn follow_highlight(menu: &MenuRef, active: Option<usize>) {
    menu.moving.scroll.take();
    let Some(active) = active else {
        menu.moving.at_once.set(false);
        return;
    };
    let Some(item) = menu.item(active) else { return };
    let now = menu.moving.at_once.get();
    focus::enqueue(Some(item.clone()), now, false);
    if menu.moving.by_pointer.get() {
        return;
    }
    let scroll = move || {
        let options = web::ScrollIntoViewOptions::new();
        options.set_block(web::ScrollLogicalPosition::Nearest);
        options.set_inline(web::ScrollLogicalPosition::Nearest);
        item.scroll_into_view_with_scroll_into_view_options(&options);
    };
    if now {
        scroll();
    } else {
        menu.moving.scroll.replace(Some(Frame::next(move |_| scroll())));
    }
}

fn stop(event: &KeyboardEvent) {
    event.prevent_default();
    event.stop_propagation();
}

fn close_to_trigger(menu: &MenuRef) {
    menu.close();
    if let Some(trigger) = menu.trigger.borrow().clone() {
        let _ = trigger.focus();
    }
}

pub fn opens(key: &str) -> bool {
    key == if is_rtl() { "ArrowLeft" } else { "ArrowRight" }
}
fn closes(key: &str) -> bool {
    key == if is_rtl() { "ArrowRight" } else { "ArrowLeft" }
}

/// A key anywhere in the popup, also one that came up from a submenu.
pub fn key_in_popup(menu: &MenuRef, event: &KeyboardEvent) {
    type_ahead(menu, event);
    let key = event.key();
    let Some(popup) = menu.popup.borrow().clone() else { return };
    if key == "Tab" && event.shift_key() {
        let target = event.target_element();
        if target.is_none() || popup.contains(target.as_deref()) {
            stop(event);
            close_to_trigger(menu);
        }
        return;
    }
    menu.moving.by_pointer.set(false);
    menu.moving.at_once.set(true);
    if event.key_code() == 229 || !menu.is_open() {
        return;
    }
    if closes(&key) {
        if menu.parent.is_some() {
            stop(event);
        }
        close_to_trigger(menu);
        return;
    }
    let items = menu.elements();
    let first = || items.iter().position(is_there);
    let last = || items.iter().rposition(is_there);
    match key.as_str() {
        "Home" | "End" => {
            stop(event);
            menu.active.set(if key == "Home" { first() } else { last() });
        }
        "ArrowDown" | "ArrowUp" => {
            stop(event);
            let down = key == "ArrowDown";
            let focused = focus::active_element();
            let on_none = focused.as_ref().is_some_and(|focused| {
                popup.contains(Some(focused)) && !items.iter().any(|item| item.contains(Some(focused)))
            });
            if on_none {
                let start = if down { first() } else { last() };
                if menu.active_now() == start {
                    follow_highlight(menu, start);
                }
                menu.active.set(start);
                return;
            }
            let (next, wrapped) = next_item(&items, menu.active_now(), down);
            if wrapped {
                menu.moving.at_once.set(false);
            }
            menu.active.set(next);
        }
        _ => {}
    }
}

/// What was typed to find an item.
#[derive(Default)]
pub struct Typing {
    text: RefCell<String>,
    from: Cell<Option<usize>>,
    found: Cell<Option<usize>>,
    /// Space belongs to the text now and picks nothing.
    pub goes_on: Cell<bool>,
    ends: RefCell<Option<Timer>>,
}
impl Typing {
    fn end(&self) {
        self.text.take();
        self.goes_on.set(false);
    }
    /// The focus left the menu and its trigger.
    pub fn left(&self) {
        self.ends.take();
        self.end();
        self.from.set(self.found.get());
    }
    pub fn reset(&self) {
        self.left();
        self.found.set(None);
    }
}

pub fn type_ahead(menu: &MenuRef, event: &KeyboardEvent) {
    let menu = menu.clone();
    let typing = &menu.typing;
    let key = event.key();
    let labels = menu.labels();
    let there: Vec<bool> = menu.elements().iter().map(|item| !item.is_connected() || is_there(item)).collect();
    let is_there = |index: usize| there.get(index).copied().unwrap_or(false);
    let find = |text: &str, start: usize| {
        let text = text.to_lowercase();
        (0..labels.len())
            .map(|step| (start + step) % labels.len())
            .find(|&index| is_there(index) && labels.get(index).is_some_and(|label| label.to_lowercase().starts_with(&text)))
    };
    let before = typing.text.borrow().clone();
    if !before.is_empty() {
        if key == " " {
            stop(event);
            typing.goes_on.set(true);
        } else if !before.starts_with(' ') && find(&before, 0).is_none() {
            typing.goes_on.set(false);
        }
    }
    let is_character = key.encode_utf16().count() == 1;
    if !is_character || event.ctrl_key() || event.meta_key() || event.alt_key() {
        return;
    }
    if menu.is_open() && key != " " {
        stop(event);
        typing.goes_on.set(true);
    }
    let is_new = before.is_empty();
    let active = menu.active_now();
    if is_new {
        typing.from.set(active);
    }
    // The same letter again goes to the next item with it, unless a label begins with a letter twice.
    let may_repeat = labels.iter().enumerate().all(|(index, label)| {
        let mut letters = label.chars().flat_map(char::to_lowercase);
        let (one, two) = (letters.next(), letters.next());
        one.is_none() || !is_there(index) || one != two
    });
    let text = if may_repeat && before == key {
        typing.from.set(typing.found.get());
        key.clone()
    } else {
        before + &key
    };
    typing.text.replace(text.clone());
    typing.ends.replace(Some(Timer::after(
        TYPING_ENDS_MS,
        with!((menu) move || {
            menu.typing.from.set(menu.typing.found.get());
            menu.typing.end();
        }),
    )));
    let from = if is_new { active } else { typing.from.get() };
    if let Some(index) = find(&text, from.map_or(0, |from| from + 1)) {
        if menu.is_open() {
            menu.active.set(Some(index));
        }
        typing.found.set(Some(index));
    } else if key != " " {
        typing.end();
    }
}
