// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/plain-text 0.54.0 src/index.ts and @lexical/clipboard 0.54.0 src/clipboard.ts

//! What the keys and the clipboard do in a field of plain text.

use super::caret::{At, Caret, CaretRange};
use super::commands::*;
use super::delete::select_all;
use super::dom;
use super::dom_selection::is_captured;
use super::editor::Editor;
use super::node::ROOT;
use super::selection::{PointKind, RangeSel};
use super::tree::Dir;
use super::update::{self, tag, UpdateOptions};
use super::wide::Wide;
use wasm_bindgen::JsCast;
use web_sys::{ClipboardEvent, DataTransfer, DragEvent, Event, KeyboardEvent, MouseEvent};

const DRAG_KIND: &str = "application/x-lexical-drag";

fn insert_transfer(transfer: &DataTransfer, selection: &RangeSel) {
    let get = |kind: &str| Wide::from_js(&dom::get_data(transfer, kind));
    let text = get("text/plain");
    selection.insert_raw_text(&if text.is_empty() { get("text/uri-list") } else { text });
}

/// Runs with the selection, when there is one.
fn with_selection(f: impl FnOnce(RangeSel)) -> bool {
    update::selection().map(f).is_some()
}

fn is_from_input(event: Option<&Event>, editor: &Editor) -> bool {
    event.and_then(|event| dom::target_node(event.target())).is_some()
        && is_captured(dom::active_element().as_ref(), editor)
}

fn copy(event: Option<&Event>, editor: &Editor) {
    let event = event.cloned();
    editor.update(move || {
        let transfer = event.as_ref().filter(|event| !event.has_type::<KeyboardEvent>()).and_then(dom::transfer);
        let selection = update::selection().filter(|selection| !selection.is_collapsed());
        if let Some(((event, transfer), selection)) = event.as_ref().zip(transfer).zip(selection) {
            event.prevent_default();
            dom::set_data(&transfer, "text/plain", &selection.text().js());
        }
    });
}

fn arrow(event: &KeyboardEvent, backward: bool) -> bool {
    let Some(selection) = update::selection().filter(|selection| selection.must_move_itself(backward)) else {
        return false;
    };
    event.prevent_default();
    selection.move_character(event.shift_key(), backward);
    true
}

pub fn register(editor: &Editor) -> Off {
    let on = editor;
    let with = |f: fn(&Editor, &Option<Event>)| {
        let weak = editor.downgrade();
        move |event: &Option<Event>| {
            let Some(editor) = weak.upgrade() else { return false };
            if update::selection().is_none() || is_from_input(event.as_ref(), &editor) {
                return false;
            }
            f(&editor, event);
            true
        }
    };
    let copies = with(|editor, event| copy(event.as_ref(), editor));
    let cuts = with(|editor, event| {
        copy(event.as_ref(), editor);
        editor.update_with(UpdateOptions::tag(tag::CUT), || {
            with_selection(|selection| selection.remove_text());
        });
    });
    let pastes = with(|editor, event| {
        let Some(event) = event.clone() else { return };
        event.prevent_default();
        editor.update_with(UpdateOptions::tag(tag::PASTE), move || {
            let transfer = event.dyn_ref::<ClipboardEvent>().and_then(|event| event.clipboard_data());
            if let Some((transfer, selection)) = transfer.zip(update::selection()) {
                insert_transfer(&transfer, &selection);
            }
        });
    });
    let erase = |backward: bool| {
        let weak = editor.downgrade();
        move |event: &KeyboardEvent| {
            if update::selection().is_none() {
                return false;
            }
            event.prevent_default();
            weak.upgrade().is_some_and(|editor| editor.dispatch(DELETE_CHARACTER, backward))
        }
    };
    let (enter, drop, drag) = (editor.downgrade(), editor.downgrade(), editor.downgrade());
    off_all([
        on.on_command(DELETE_CHARACTER, Priority::Editor, |back| with_selection(|it| it.delete_character(*back))),
        on.on_command(DELETE_WORD, Priority::Editor, |back| with_selection(|it| it.delete_word(*back))),
        on.on_command(DELETE_LINE, Priority::Editor, |back| with_selection(|it| it.delete_line(*back))),
        on.on_command(CONTROLLED_TEXT_INSERTION, Priority::Editor, |what| {
            with_selection(|selection| match what {
                Insertion::Text(text) => selection.insert_text(text.clone()),
                Insertion::Event(event) => match (event.data_transfer(), dom::event_data(event)) {
                    (Some(transfer), _) => insert_transfer(&transfer, &selection),
                    (None, Some(data)) if data.length() > 0 => selection.insert_text(Wide::from_js(&data)),
                    _ => {}
                },
            })
        }),
        on.on_command(REMOVE_TEXT, Priority::Editor, |_| with_selection(|it| it.remove_text())),
        on.on_command(INSERT_LINE_BREAK, Priority::Editor, |stay| with_selection(|it| it.insert_line_break(*stay))),
        on.on_command(INSERT_PARAGRAPH, Priority::Editor, |_| with_selection(|it| it.insert_line_break(false))),
        on.on_command(KEY_ARROW_LEFT, Priority::Editor, |event| arrow(event, true)),
        on.on_command(KEY_ARROW_RIGHT, Priority::Editor, |event| arrow(event, false)),
        on.on_command(KEY_BACKSPACE, Priority::Editor, erase(true)),
        on.on_command(KEY_DELETE, Priority::Editor, erase(false)),
        on.on_command(KEY_ENTER, Priority::Editor, move |event| {
            if update::selection().is_none() {
                return false;
            }
            if let Some(event) = event {
                event.prevent_default();
            }
            enter.upgrade().is_some_and(|editor| editor.dispatch(INSERT_LINE_BREAK, false))
        }),
        on.on_command(SELECT_ALL, Priority::Editor, |_| {
            select_all();
            true
        }),
        on.on_command(COPY, Priority::Editor, copies),
        on.on_command(CUT, Priority::Editor, cuts),
        on.on_command(PASTE, Priority::Editor, move |event| pastes(&Some(event.clone()))),
        on.on_command(DROP, Priority::Editor, move |event| {
            drop.upgrade().is_some_and(|editor| drop_text(event.unchecked_ref(), &editor))
        }),
        on.on_command(DRAGSTART, Priority::Editor, move |event| {
            let transfer = event.unchecked_ref::<DragEvent>().data_transfer();
            with_selection(|selection| {
                if let Some((transfer, editor)) = transfer.zip(drag.upgrade()).filter(|_| !selection.is_collapsed()) {
                    let _ = transfer.set_data(DRAG_KIND, &format!("{{\"editorKey\":\"{}\"}}", editor.id()));
                }
            })
        }),
    ])
}

/// Where the mouse lets go.
fn drop_caret(event: &MouseEvent, editor: &Editor) -> Option<Caret> {
    let range = dom::range_from_point(event.client_x() as f64, event.client_y() as f64)?;
    let (dom, offset) = (range.start_container().ok()?, range.start_offset().ok()? as i32);
    let node = dom::key_near(&dom, editor.id()).filter(|key| key.exists())?;
    if node.is_text() {
        return Some(Caret::text(node, Dir::Next, offset));
    }
    if node.is_element() && editor.element_of(node).is_some_and(|own| own.is_same_node(Some(&dom))) {
        return Some(Caret::at_index(node, offset, Dir::Next));
    }
    Some(Caret::at_index(node.parent()?, node.index() + !node.is_element() as i32, Dir::Next))
}

/// Out of the texts and inline elements it stands at the edge of.
fn outermost(point: Caret) -> Caret {
    let mut caret = point;
    if let At::Text(offset) = caret.at {
        if offset == 0 {
            caret = caret.as_sibling().rewound();
        } else if offset == caret.origin.text_size() {
            caret = caret.as_sibling();
        } else {
            return caret;
        }
    }
    while let Some(parent) = caret.parent().filter(|parent| parent.is_inline() && !parent.is_root()) {
        let around = Caret::sibling(parent, Dir::Next);
        if caret.is_child() {
            caret = around.rewound();
        } else if caret.node().is_none() {
            caret = around;
        } else {
            break;
        }
    }
    caret
}

/// The field that what is dragged comes from.
pub fn drag_source(transfer: &DataTransfer) -> Option<u32> {
    let marker = transfer.get_data(DRAG_KIND).unwrap_or_default();
    marker.strip_prefix("{\"editorKey\":\"")?.strip_suffix("\"}")?.parse().ok()
}

pub fn is_shown(field: u32) -> bool {
    super::events::root_of(field).is_some()
}

/// Has the field the text was dragged from take it away there.
pub fn tell_dropped_elsewhere(source: u32) {
    let Some(root) = super::events::root_of(source) else { return };
    let init = web_sys::InputEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_input_type("deleteByDrag");
    if let Ok(event) = web_sys::InputEvent::new_with_event_init_dict("beforeinput", &init) {
        let _ = root.dispatch_event(&event);
    }
}

/// Text dragged from a field: cut there and pasted here. Other things are left to whoever wants them.
fn drop_text(event: &DragEvent, editor: &Editor) -> bool {
    let Some(transfer) = event.data_transfer() else { return false };
    let Some((from, drop)) = drag_source(&transfer).zip(drop_caret(event, editor)) else { return false };
    let is_own = from == editor.id();
    let selection = update::selection();
    if is_own {
        let Some(selection) = selection.as_ref().filter(|selection| !selection.is_collapsed()) else { return false };
        let range = selection.carets().towards(Dir::Next);
        let drop = outermost(drop);
        if outermost(range.anchor).order(drop).is_le() && drop.order(outermost(range.focus)).is_le() {
            event.prevent_default();
            return true;
        }
    }
    let caret = drop.normalized();
    let caret = match caret.at {
        At::Text(0) => caret.as_sibling().rewound(),
        At::Text(offset) if offset < caret.origin.text_size() => {
            let first = caret.origin.split_text(&[offset]).first().copied();
            Caret::sibling(first.unwrap_or(caret.origin), Dir::Next)
        }
        At::Text(_) => caret.as_sibling(),
        _ => caret,
    };
    let other_side = caret.flipped();
    if let Some(selection) = selection.filter(|_| is_own) {
        selection.remove_text();
    }
    let caret = if caret.origin.is_attached() { caret } else { other_side };
    let place = (ROOT, 0, PointKind::Element);
    let selection = update::selection().unwrap_or_else(|| RangeSel::new(place, place, 0, "".into()));
    selection.set_carets(CaretRange::new(caret, caret));
    update::set_selection(Some(selection.clone()));
    insert_transfer(&transfer, &selection);
    if !is_own {
        tell_dropped_elsewhere(from);
    }
    event.prevent_default();
    true
}
