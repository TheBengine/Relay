// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerHandle.ts and the handle in LexicalComposerInput.tsx

//! What the composer around the field asks of it.

use super::command_option::CommandOption;
use super::composer_history::reset_composer_history;
use super::composer_insert_payload::ComposerInsertPayload;
use super::composer_offsets::*;
use super::composer_serialization::{hydrate_composer_from_draft, project_composer, ComposerProjection};
use super::composer_special_mention::COMPOSER_RESCAN_TAG;
use super::slash_slot_autocomplete_query::SlashSlotAutocompleteContext;
use super::slash_slots::{self, SlashOptionalContext, SlashSlotChoiceContext};
use super::textarea_segment_manager::MentionSegment;
use crate::core::dom;
use crate::core::editor::Editor;
use crate::core::update::{self, UpdateOptions};
use crate::core::wide::Wide;
use std::cell::Cell;
use std::rc::Rc;

pub type ComposerSelectionRange = super::markdown_spans::SourceRange;

/// What the field holds while it is shown, with the props the handle and the commands follow.
pub struct ComposerField {
    pub editor: Editor,
    pub plain_text: Cell<bool>,
    pub disabled: Cell<bool>,
    pub markdown_parser_flags: Cell<u32>,
    pub last_selection: Cell<Option<ComposerSelectionRange>>,
}
impl ComposerField {
    pub fn select_last_selection_or_end(&self) {
        match self.last_selection.get() {
            Some(saved) => select_composer_range(saved.start, saved.end),
            None => select_composer_offset(get_composer_display_text().len()),
        }
    }
}

#[derive(Clone)]
pub struct ComposerHandle(pub(super) Rc<ComposerField>);
impl PartialEq for ComposerHandle {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

fn discrete(tag: Option<&'static str>) -> UpdateOptions {
    let mut options = UpdateOptions::discrete();
    options.tags.extend(tag);
    options
}

impl ComposerHandle {
    pub fn editor(&self) -> &Editor {
        &self.0.editor
    }
    pub fn focus(&self) {
        if self.0.disabled.get() {
            return;
        }
        let field = self.0.clone();
        self.editor().update_with(UpdateOptions::discrete(), move || {
            if update::selection().is_none() {
                field.select_last_selection_or_end();
            }
        });
        self.editor().focus(None, false);
    }
    pub fn is_focused(&self) -> bool {
        let active = dom::active_element();
        self.editor().root_element().is_some_and(|root| active.is_some_and(|it| root.is_same_node(Some(&it))))
    }
    /// `getDisplayValue`, `getSegments` and `getWireValue` in one.
    pub fn projection(&self) -> ComposerProjection {
        self.editor().read(project_composer)
    }
    pub fn markdown_parser_flags(&self) -> u32 {
        self.0.markdown_parser_flags.get()
    }
    pub fn text_up_to_cursor(&self) -> Wide {
        self.editor().read(get_text_up_to_cursor)
    }
    /// Without a selection the last one there was.
    pub fn selection(&self) -> Option<ComposerSelectionRange> {
        let selection = self.editor().read(get_composer_selection_range);
        if selection.is_some() {
            self.0.last_selection.set(selection);
        }
        self.0.last_selection.get()
    }
    pub fn replace_range(&self, start: i32, end: i32, payload: ComposerInsertPayload, spacing: ComposerInsertSpacing) {
        let field = self.0.clone();
        self.editor().update(move || replace_composer_range(start, end, &payload, spacing, field.plain_text.get()));
    }
    pub fn insert_slash_command(&self, name: &str, options: Rc<[CommandOption]>, start: i32, end: i32) {
        let (field, name) = (self.0.clone(), Wide::from(name));
        self.editor().update(move || {
            if field.plain_text.get() {
                replace_composer_text(start, end, name.concat(&" ".into()));
            } else {
                slash_slots::insert_slash_command(name, &options, start, end);
            }
        });
    }
    pub fn insert_text_at_cursor(&self, text: Wide) {
        let field = self.0.clone();
        self.editor().update(move || {
            if update::selection().is_none() {
                field.select_last_selection_or_end();
            }
            if let Some(selection) = update::selection() {
                selection.insert_raw_text(&text);
            }
        });
    }
    pub fn wrap_selection(&self, prefix: &'static str, suffix: &'static str) {
        self.editor().update(move || wrap_composer_selection(prefix, suffix));
    }
    pub fn delete_selection(&self) {
        self.editor().update(|| {
            if let Some(selection) = update::selection() {
                selection.insert_text("");
            }
        });
    }
    pub fn clear(&self) {
        self.put(Wide::default(), Vec::new(), None);
    }
    pub fn hydrate(&self, display: Wide, segments: Vec<MentionSegment>) {
        self.put(display, segments, Some(COMPOSER_RESCAN_TAG));
    }
    fn put(&self, display: Wide, segments: Vec<MentionSegment>, tag: Option<&'static str>) {
        let field = self.0.clone();
        let end = display.len();
        field.last_selection.set(Some(ComposerSelectionRange { start: end, end }));
        self.editor().update_with(discrete(tag), move || {
            hydrate_composer_from_draft(&display, &segments, field.plain_text.get());
            select_composer_offset(end);
        });
        reset_composer_history(self.editor());
    }
    pub fn active_slot_autocomplete_context(&self) -> Option<SlashSlotAutocompleteContext> {
        self.editor().read(slash_slots::get_active_slot_autocomplete_context)
    }
    pub fn active_slot_choice_context(&self) -> Option<SlashSlotChoiceContext> {
        self.editor().read(slash_slots::get_active_slot_choice_context)
    }
    pub fn apply_slot_choice(&self, name: &str) {
        let name = Wide::from(name);
        self.editor().update(move || slash_slots::apply_slot_choice(name));
    }
    pub fn apply_slot_payload(&self, payload: ComposerInsertPayload) {
        self.editor().update(move || slash_slots::apply_slot_payload(&payload));
    }
    pub fn active_optional_context(&self) -> Option<SlashOptionalContext> {
        self.editor().read(slash_slots::get_active_optional_context)
    }
    pub fn apply_optional_choice(&self, name: &str) {
        let name: Rc<str> = name.into();
        self.editor().update(move || slash_slots::apply_optional_choice(&name));
    }
}
