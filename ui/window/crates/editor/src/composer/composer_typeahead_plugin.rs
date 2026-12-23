// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerTypeaheadPlugin.tsx and
// libs/@lexical/react/src/LexicalTypeaheadMenuPlugin.tsx, shared/LexicalMenu.tsx

//! The menu of suggestions for `@`, `#`, `:` and `/`: when it opens, and its keys. What it holds
//! and how it looks comes from the composer around the field.

use super::composer_offsets::get_text_up_to_cursor;
use super::composer_typeahead_trigger::{build_composer_menu_match, MenuTextMatch};
use super::slash_slots::{get_active_optional_context, get_active_slot_autocomplete_context};
use crate::core::commands::*;
use crate::core::scroll::scroll_parent;
use crate::core::editor::Editor;
use crate::core::node::ROOT;
use crate::core::selection::PointKind;
use crate::core::update::{self, tag, UpdateOptions};
use crate::core::wide::Wide;
use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;
use view::dom::{document, window};
use view::prelude::*;
use web_sys::{HtmlElement, KeyboardEvent, Range};

/// The list of suggestions. The field only needs to know how long it is and when it is another.
#[derive(Clone)]
pub struct SuggestionList {
    list: Rc<dyn Any>,
    len: usize,
}
impl SuggestionList {
    pub fn new<T: 'static>(list: Rc<Vec<T>>) -> Self {
        Self { len: list.len(), list }
    }
}
impl PartialEq for SuggestionList {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.list, &other.list)
    }
}
impl Default for SuggestionList {
    fn default() -> Self {
        Self::new(Rc::new(Vec::<()>::new()))
    }
}

/// What `Autocomplete` is drawn with, besides what the composer knows itself.
#[derive(Clone)]
pub struct SuggestionMenu {
    pub selected_index: usize,
    pub set_selected_index: Callback<usize>,
    pub on_select: Callback<usize>,
    pub main_axis_offset: Option<i32>,
}

/// The suggestions for what is being written: the `autocomplete…` props of the source.
#[derive(Clone)]
pub struct ComposerSuggestions {
    pub options: SuggestionList,
    pub enabled: bool,
    /// The caret is in an argument of a slash command.
    pub slot_menu_active: bool,
    pub listbox_id: Str,
    pub on_select: Callback<usize>,
    pub menu: Callback<SuggestionMenu, Node>,
}
impl ComposerSuggestions {
    pub(super) fn len(&self) -> usize {
        self.options.len
    }
}

pub fn get_autocomplete_option_id(listbox_id: &str, index: usize) -> String {
    format!("{listbox_id}-option-{index}")
}

#[derive(Clone)]
struct Resolution {
    found: MenuTextMatch,
    range: Range,
}

fn text_up_to_anchor() -> Option<Wide> {
    let selection = update::selection().filter(|selection| selection.is_collapsed())?;
    let anchor = &selection.anchor;
    let is_text = anchor.kind() == PointKind::Text && anchor.key().is_simple_text();
    is_text.then(|| anchor.key().text_content().head(anchor.offset()))
}

fn range_from(lead_offset: i32) -> Option<Range> {
    let selection = window().get_selection().ok()??;
    let anchor = selection.anchor_node().filter(|_| selection.is_collapsed())?;
    let range = document().create_range().ok()?;
    range.set_start(&anchor, u32::try_from(lead_offset).ok()?).ok()?;
    range.set_end(&anchor, selection.anchor_offset()).ok()?;
    Some(range)
}

fn resolve(available: bool) -> Option<Resolution> {
    let text = text_up_to_anchor().filter(|_| available)?;
    if get_active_slot_autocomplete_context().is_some() || get_active_optional_context().is_some() {
        return None;
    }
    let found = build_composer_menu_match(&get_text_up_to_cursor(), &text)?;
    Some(Resolution { range: range_from(found.lead_offset)?, found })
}

/// The written word stands inside what is visible of the field.
fn is_in_view(range: &Range, scroller: &HtmlElement) -> bool {
    const MARGIN: f64 = 6.0;
    let (word, around) = (range.get_bounding_client_rect(), scroller.get_bounding_client_rect());
    let top = word.top() + word.height() + 3.0;
    top >= around.top() - MARGIN && top <= around.bottom() + MARGIN
}

#[component]
pub fn ComposerTypeaheadPlugin(editor: Editor, suggestions: ComposerSuggestions, active: Rc<Cell<bool>>) -> Node {
    let resolution = use_state(|| None::<Resolution>);
    let is_open = use_ref(|| false);
    let has_options = suggestions.enabled && suggestions.len() > 0;
    let available = use_ref(|| false);
    available.set(has_options);
    let close = use_callback((), with!((active) move |()| {
        if is_open.replace(false) {
            active.set(false);
            resolution.set_always(None);
        }
    }));

    let was_available = use_ref(|| false);
    use_layout_effect(has_options, with!((editor) move || {
        if was_available.replace(has_options) != has_options {
            editor.update_with(UpdateOptions::tag(tag::HISTORY_MERGE), || ROOT.mark_dirty());
        }
    }));
    use_effect((), with!((editor, close) move || {
        let (updated, editable) = (editor.downgrade(), close.clone());
        Cleanup::new(off_all([
            editor.on_update(move |_| {
                let Some(editor) = updated.upgrade() else { return };
                let found = editor.read_latest(|| resolve(available.get()).filter(|_| editor.is_editable()));
                if found.is_some() {
                    is_open.set(true);
                    resolution.set_always(found);
                } else if !editor.is_editable() || !editor.is_composing() {
                    close.run();
                }
            }),
            editor.on_editable(move |now| {
                if !now {
                    editable.run();
                }
            }),
        ]))
    }));

    let Some(Resolution { found, range }) = resolution.get() else { return Node::Empty };
    active.set(has_options);
    jsx! { <Menu editor={editor} suggestions={suggestions} found={found} range={range} close={close} /> }
}

#[component]
fn Menu(
    editor: Editor,
    suggestions: ComposerSuggestions,
    found: MenuTextMatch,
    range: Range,
    close: Callback,
) -> Node {
    let highlighted = use_state(|| 0_usize);
    let count = suggestions.len();
    let selected = highlighted.get().min(count.saturating_sub(1));
    use_effect(found.matching_string.clone(), move || highlighted.set(0));

    let choose = use_latest(with!((editor, close, suggestions) move |index: usize| {
        let (found, close, on_select) = (found.clone(), close.clone(), suggestions.on_select.clone());
        editor.update(move || {
            split_node_containing_query(&found);
            close.run();
            on_select.call(index);
        });
    }));
    let latest = use_ref(|| (0, 0));
    latest.set((count, selected));
    use_effect((), with!((editor, close, choose) move || {
        let taken = |event: &KeyboardEvent| {
            event.prevent_default();
            event.stop_immediate_propagation();
            true
        };
        let step = move |event: &KeyboardEvent, back: bool| {
            let (count, selected) = latest.get();
            if count > 0 {
                highlighted.set((selected + if back { count - 1 } else { 1 }) % count);
            }
            taken(event)
        };
        let enter = choose.clone();
        Cleanup::new(off_all([
            editor.on_command(KEY_ARROW_DOWN, Priority::Low, move |event| step(event, false)),
            editor.on_command(KEY_ARROW_UP, Priority::Low, move |event| step(event, true)),
            editor.on_command(KEY_ESCAPE, Priority::Low, move |event| {
                close.run();
                taken(event)
            }),
            editor.on_command(KEY_TAB, Priority::Low, move |event| {
                let (count, selected) = latest.get();
                if count == 0 {
                    return false;
                }
                choose.call(selected);
                taken(event)
            }),
            editor.on_command(KEY_ENTER, Priority::Low, move |event| {
                let (count, selected) = latest.get();
                if count == 0 || event.as_ref().is_some_and(KeyboardEvent::shift_key) {
                    return false;
                }
                enter.call(selected);
                event.as_ref().is_none_or(taken)
            }),
        ]))
    }));
    let place = use_ref(|| range.clone());
    place.set(range);
    use_effect((), with!((editor) move || {
        let scroller = editor.root_element().map(|root| scroll_parent(&root))?;
        let was_in_view = Cell::new(is_in_view(&place.get(), &scroller));
        let scrolled = move |_: web::Event| {
            let now = is_in_view(&place.get(), &scroller);
            if was_in_view.replace(now) && !now {
                close.run();
            }
        };
        Some(Listener::with(&document(), "scroll", Listen { passive: Some(true), ..Listen::CAPTURE }, scrolled))
    }));

    let shown = suggestions.enabled && count > 0;
    let listbox_id = suggestions.listbox_id.clone();
    use_layout_effect((shown, listbox_id.clone(), selected), with!((editor) move || {
        shown.then(|| point_to_option(&editor, &listbox_id, selected))
    }));
    if !shown {
        return Node::Empty;
    }
    suggestions.menu.call(SuggestionMenu {
        selected_index: selected,
        set_selected_index: Callback::new(move |index| highlighted.set(index)),
        on_select: choose,
        main_axis_offset: None,
    })
}

/// Tells screen readers which option is chosen while the caret stays in the field.
pub(super) fn point_to_option(editor: &Editor, listbox_id: &str, index: usize) -> Cleanup {
    let Some(root) = editor.root_element() else { return Cleanup::NONE };
    let _ = root.set_attribute("aria-controls", listbox_id);
    let _ = root.set_attribute("aria-activedescendant", &get_autocomplete_option_id(listbox_id, index));
    let listbox_id = listbox_id.to_owned();
    Cleanup::new(move || {
        let _ = root.remove_attribute("aria-activedescendant");
        if root.get_attribute("aria-controls").as_deref() == Some(&listbox_id) {
            let _ = root.remove_attribute("aria-controls");
        }
    })
}

/// How much of the text before the caret the suggestion replaces.
fn full_match_offset(text: &Wide, entry: &Wide, offset: i32) -> i32 {
    let fits = |length: &i32| *length > 0 && text.tail((text.len() - length).max(0)) == entry.head(*length);
    (offset..=entry.len()).rev().find(fits).unwrap_or(offset)
}

fn split_node_containing_query(found: &MenuTextMatch) {
    let Some(text) = text_up_to_anchor() else { return };
    let Some(anchor) = update::selection().map(|selection| selection.anchor.key()) else { return };
    let start = text.len() - full_match_offset(&text, &found.matching_string, found.replaceable_string.len());
    match start {
        ..0 => {}
        0 => drop(anchor.split_text(&[text.len()])),
        _ => drop(anchor.split_text(&[start, text.len()])),
    }
}
