// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/SlashSlotAutocompletePlugin.tsx

//! The menu of suggestions for the argument of a slash command.

use super::composer_ime::is_ime_composing;
use super::composer_typeahead_modifier_guard::has_modifier;
use super::composer_typeahead_plugin::{point_to_option, ComposerSuggestions, SuggestionMenu};
use crate::core::commands::*;
use crate::core::editor::Editor;
use std::cell::Cell;
use std::rc::Rc;
use view::prelude::*;
use web_sys::KeyboardEvent;

const SLASH_SLOT_AUTOCOMPLETE_MAIN_AXIS_OFFSET: i32 = 8;

#[component]
pub fn SlashSlotAutocompletePlugin(editor: Editor, suggestions: ComposerSuggestions, active: Rc<Cell<bool>>) -> Node {
    let selected = use_state(|| 0_usize);
    let ComposerSuggestions { enabled, listbox_id, .. } = suggestions.clone();
    let (count, index) = (suggestions.len(), selected.get());
    let visible = enabled && count > 0;
    let latest = use_ref(|| (visible, suggestions.clone()));
    latest.set((visible, suggestions.clone()));

    use_effect(suggestions.options.clone(), move || selected.set(0));
    use_layout_effect((enabled, visible), move || {
        enabled.then(|| {
            active.set(visible);
            Cleanup::new(move || active.set(false))
        })
    });
    use_effect((visible, listbox_id.clone(), index), with!((editor) move || {
        visible.then(|| point_to_option(&editor, &listbox_id, index))
    }));
    use_effect((), with!((editor) move || {
        let is_for_menu = move |event: &KeyboardEvent| latest.with(|(visible, _)| *visible) && !has_modifier(event);
        let step = move |event: &KeyboardEvent, back: bool| {
            if !is_for_menu(event) {
                return false;
            }
            event.prevent_default();
            let count = latest.with(|(_, suggestions)| suggestions.len());
            selected.update(|index| *index = (*index + if back { count - 1 } else { 1 }) % count);
            true
        };
        let choose = move |event: &KeyboardEvent| {
            if !is_for_menu(event) || is_ime_composing(event) {
                return false;
            }
            event.prevent_default();
            let (_, suggestions) = latest.get();
            let index = selected.get();
            if index >= suggestions.len() {
                return false;
            }
            suggestions.on_select.call(index);
            true
        };
        Cleanup::new(off_all([
            editor.on_command(KEY_ARROW_DOWN, Priority::Low, move |event| step(event, false)),
            editor.on_command(KEY_ARROW_UP, Priority::Low, move |event| step(event, true)),
            editor.on_command(KEY_ENTER, Priority::Low, move |event| event.as_ref().is_some_and(choose)),
            editor.on_command(KEY_TAB, Priority::Low, choose),
        ]))
    }));
    if !visible {
        return Node::Empty;
    }
    suggestions.menu.call(SuggestionMenu {
        selected_index: index,
        set_selected_index: Callback::new(move |index| selected.set(index)),
        on_select: suggestions.on_select,
        main_axis_offset: Some(SLASH_SLOT_AUTOCOMPLETE_MAIN_AXIS_OFFSET),
    })
}
