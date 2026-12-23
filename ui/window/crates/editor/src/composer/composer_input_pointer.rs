// SPDX-License-Identifier: AGPL-3.0-or-later
// From the pointer handlers in fluxer_app/src/features/lexical/composer/LexicalComposerInput.tsx

use super::composer_offsets::{expand_composer_selection_to_lines, select_composer_node_boundary};
use super::nodes::slash_slot_node::{select_slash_slot_value_end, SlashSlotNode};
use crate::core::dom;
use crate::core::editor::Editor;
use crate::core::node::Key;
use crate::core::update::UpdateOptions;
use view::prelude::*;

const PILLS: &str =
    "[data-lexical-composer-mention], [data-lexical-composer-emoji], [data-lexical-composer-standard-emoji]";

fn closest(event: &MouseEvent, selector: &str) -> Option<web::Element> {
    event.target_element()?.closest(selector).ok()?
}

fn node_of(editor: &Editor, host: &web::Element) -> Option<Key> {
    dom::key_near(host, editor.id()).filter(|key| key.exists())
}

pub(super) fn pointer_down(event: &PointerEvent, editor: &Editor) {
    let event: MouseEvent = event.cast();
    let Some(root) = editor.root_element() else { return };
    if let Some(slot) = closest(&event, "[data-lexical-composer-slot]").filter(|slot| root.contains(Some(slot))) {
        let node = editor.read(|| {
            node_of(editor, &slot).filter(|node| node.is::<SlashSlotNode>() && node.text_size() == 0)
        });
        if let Some(node) = node {
            event.prevent_default();
            editor.update(move || {
                if node.is::<SlashSlotNode>() {
                    select_slash_slot_value_end(node);
                }
            });
            editor.focus(None, false);
        }
        return;
    }
    let Some(host) = closest(&event, PILLS).filter(|host| root.contains(Some(host))) else { return };
    event.prevent_default();
    let rect = host.get_bounding_client_rect();
    let on_the_left = f64::from(event.client_x()) < rect.left() + rect.width() / 2.0;
    let after = on_the_left == dom::is_rtl(&host);
    let inside = editor.clone();
    editor.update_with(UpdateOptions::discrete(), move || {
        if let Some(node) = node_of(&inside, &host) {
            select_composer_node_boundary(node, after);
        }
    });
    editor.focus(None, false);
}

/// Three clicks take whole lines.
pub(super) fn triple_click(event: &MouseEvent, editor: &Editor) {
    if event.detail() == 3 && event.button() == 0 {
        editor.update_with(UpdateOptions::discrete(), expand_composer_selection_to_lines);
    }
}

/// The right button takes the word under it, so that the menu has something to work on.
pub(super) fn context_menu(event: &MouseEvent, editor: &Editor) {
    if closest(event, PILLS).is_some() {
        return;
    }
    editor.focus(None, false);
    let Some(selection) = dom::selection().filter(web::Selection::is_collapsed) else { return };
    let Some(caret) = dom::range_from_point(event.client_x().into(), event.client_y().into()) else { return };
    let _ = selection.remove_all_ranges();
    let _ = selection.add_range(&caret);
    if selection.is_collapsed() {
        dom::modify(&selection, "move", "backward", "word");
        dom::modify(&selection, "extend", "forward", "word");
    }
}
