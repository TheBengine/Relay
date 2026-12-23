// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/LexicalComposerInput.tsx

//! The field messages are written in. What belongs to Relay (who can be mentioned, how a mention
//! looks, the menus) comes in as props and contexts.

use super::composer_blockquote::register_composer_blockquote;
use super::composer_clipboard::{register_composer_clipboard_commands, ComposerClipboardCommandState};
use super::composer_code_indent::register_composer_code_indent;
use super::composer_emoji_shortcode::{register_composer_emoji_shortcode, ComposerEmojiResolver};
use super::composer_enter::{register_composer_enter, ComposerEnterOptions};
use super::composer_handle::{ComposerField, ComposerHandle};
use super::composer_history::reset_composer_history;
use super::composer_ime::{is_ime_composing, register_composer_ime_command_guard};
use super::composer_input_pointer::{context_menu, pointer_down, triple_click};
use super::composer_line_boundary::{move_selection_to_line_boundary, register_composer_line_start_insertion};
use super::composer_markdown_highlight::{mark_all_texts_dirty, register_composer_markdown_highlight};
use super::composer_markdown_shortcuts::register_composer_markdown_shortcuts;
use super::composer_offsets::*;
use super::composer_plain_text::register_composer_plain_text;
use super::composer_serialization::{hydrate_composer_from_draft, project_composer, ComposerProjection};
use super::composer_soft_wrap_deletion::register_composer_soft_wrap_deletion;
use super::composer_special_mention::register_composer_special_mention;
use super::composer_typeahead_modifier_guard::*;
use super::composer_typeahead_plugin::{ComposerSuggestions, ComposerTypeaheadPlugin};
use super::markdown_spans::DEFAULT_COMPOSER_MARKDOWN_FLAGS;
use super::nodes::pills::COMPOSER_PLAIN_TEXT;
use super::selection_formatting_toolbar::SelectionFormattingToolbarPlugin;
use super::slash_slot_autocomplete_plugin::SlashSlotAutocompletePlugin;
use super::slash_slot_focus::{register_slash_slot_focus, SlashCommandComposerState};
use super::slash_slot_plugin::{register_slash_slot_plugin, SlotResolvers};
use super::textarea_segment_manager::MentionSegment;
use crate::core::commands::*;
use crate::core::field::{use_editor, ContentEditable, Decorators};
use crate::core::theme::{TextClasses, Theme};
use crate::core::update::{self, tag, UpdateOptions};
use crate::core::wide::Wide;
use crate::core::{history, plain_text as plain_text_field};
use crate::lexical_undo_redo_registry::register_context_menu_undo_redo;
use css::LexicalMessageComposer as styles;
use std::cell::Cell;
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

const THEME: Theme = Theme {
    paragraph: styles::paragraph,
    text: Some(TextClasses {
        bold: styles::bold,
        italic: styles::italic,
        underline: styles::underline,
        strikethrough: styles::strike,
        code: styles::code,
    }),
};
const HISTORY_DELAY_MS: f64 = 1000.0;

/// What the field calls; always the newest.
#[derive(Clone)]
struct Told {
    on_change: Callback<ComposerProjection>,
    on_cursor_move: Callback,
    on_enter: Option<Callback>,
    on_arrow_up: Callback<(), bool>,
    on_hydrated: Option<Callback<Wide>>,
    on_slash_command_state_change: Option<Callback<SlashCommandComposerState>>,
    emoji_shortcode_resolver: Option<ComposerEmojiResolver>,
    slot_resolvers: SlotResolvers,
    submit_on_enter: bool,
}

#[component]
pub fn LexicalComposerInput(
    placeholder: Str,
    disabled: bool,
    handle_ref: Ref<Option<ComposerHandle>>,
    initial_value: Option<Wide>,
    initial_segments: Option<Vec<MentionSegment>>,
    slot_resolvers: Option<SlotResolvers>,
    /// `ChatInputSettings.renderComposerAsPlainText`
    plain_text: bool,
    #[default(true)] markdown: bool,
    markdown_parser_flags: Option<u32>,
    max_wire_length: Option<i32>,
    silent_message_prefix: bool,
    emoji_shortcode_resolver: Option<ComposerEmojiResolver>,
    special_mentions_allowed: bool,
    #[default(true)] submit_on_enter: bool,
    focus_ring_target: Option<ElementRef>,
    focus_ring_enabled: bool,
    class_name: Option<Str>,
    id: Option<Str>,
    tab_index: Option<i32>,
    aria_label: Option<Str>,
    aria_labelled_by: Option<Str>,
    aria_described_by: Option<Str>,
    aria_error_message: Option<Str>,
    aria_invalid: Option<Str>,
    suggestions: Option<ComposerSuggestions>,
    /// The buttons above a selected text; not on a phone.
    #[default(true)] selection_toolbar: bool,
    on_change: Callback<ComposerProjection>,
    on_hydrated: Option<Callback<Wide>>,
    on_cursor_move: Callback,
    on_enter: Option<Callback>,
    on_arrow_up: Callback<(), bool>,
    on_key_down: Option<Callback<KeyboardEvent>>,
    on_focus: Option<Callback>,
    on_blur: Option<Callback>,
    on_slash_command_state_change: Option<Callback<SlashCommandComposerState>>,
) -> Node {
    let editor = use_editor(THEME, !disabled, move || {
        let (value, segments) = (initial_value.unwrap_or_default(), initial_segments.unwrap_or_default());
        hydrate_composer_from_draft(&value, &segments, plain_text);
    });
    let flags = markdown_parser_flags.unwrap_or(DEFAULT_COMPOSER_MARKDOWN_FLAGS);
    let field = use_memo((), || {
        Rc::new(ComposerField {
            editor: editor.clone(),
            plain_text: Cell::new(plain_text),
            disabled: Cell::new(disabled),
            markdown_parser_flags: Cell::new(flags),
            last_selection: Cell::default(),
        })
    });
    field.plain_text.set(plain_text);
    field.disabled.set(disabled);
    field.markdown_parser_flags.set(flags);
    let told = Told {
        on_change,
        on_cursor_move,
        on_enter,
        on_arrow_up,
        on_hydrated,
        on_slash_command_state_change,
        emoji_shortcode_resolver,
        slot_resolvers: slot_resolvers.unwrap_or_default(),
        submit_on_enter,
    };
    let latest = use_ref(|| told.clone());
    latest.set(told);
    // Whether the menu for words, and the one for a command's arguments, is open.
    let [typeahead, slot_typeahead]: [Rc<Cell<bool>>; 2] = use_memo((), Default::default);
    let typeahead_active: ComposerTypeaheadActiveState =
        use_memo((), with!((typeahead, slot_typeahead) move || Rc::new(move || typeahead.get() || slot_typeahead.get()) as _));
    let previous_plain_text = use_ref(|| plain_text);
    let hydration_reported = use_ref(|| false);
    let pointer_focus = use_ref(|| false);

    use_layout_effect((), with!((editor) move || Cleanup::new(plain_text_field::register(&editor))));
    use_effect((), with!((editor) move || Cleanup::new(history::register(&editor, HISTORY_DELAY_MS))));
    use_layout_effect((), with!((field) move || {
        handle_ref.set(Some(ComposerHandle(field)));
        Cleanup::new(move || handle_ref.set(None))
    }));
    use_layout_effect(
        (markdown, flags, max_wire_length, plain_text, silent_message_prefix),
        with!((field, typeahead_active) move || {
            let editor = &field.editor;
            let mut off = vec![{
                let field = field.clone();
                editor.on_update(move |updated| {
                    let changed = !updated.dirty_elements.is_empty() || !updated.dirty_leaves.is_empty();
                    let projection = updated.state.read(Some(&field.editor), || {
                        if let Some(selection) = get_composer_selection_range() {
                            field.last_selection.set(Some(selection));
                        }
                        changed.then(project_composer)
                    });
                    if let Some(projection) = projection {
                        latest.get().on_change.call(projection);
                    }
                    latest.get().on_cursor_move.run();
                })
            }];
            if plain_text {
                off.push(register_composer_plain_text(editor));
            } else {
                off.push(register_slash_slot_plugin(editor, move || latest.get().slot_resolvers, &typeahead_active));
                off.push(register_slash_slot_focus(editor, move |state| {
                    if let Some(tell) = latest.get().on_slash_command_state_change {
                        tell.call(state);
                    }
                }));
                if markdown {
                    off.push(register_composer_markdown_highlight(
                        editor,
                        flags,
                        silent_message_prefix,
                        max_wire_length,
                    ));
                    off.push(register_composer_blockquote(editor, flags));
                }
                let resolve = move |name: &Wide| latest.get().emoji_shortcode_resolver?.call(name.text());
                off.push(register_composer_emoji_shortcode(editor, resolve, flags));
            }
            if previous_plain_text.replace(plain_text) != plain_text {
                let mut options = UpdateOptions::discrete();
                options.tags.push("composer-render-mode");
                editor.update_with(options, move || {
                    let selection = capture_selection_offsets();
                    let ComposerProjection { display, segments, .. } = project_composer();
                    hydrate_composer_from_draft(&display, &segments, plain_text);
                    if let Some(selection) = selection {
                        select_composer_range(selection.anchor, selection.focus);
                    }
                });
                reset_composer_history(editor);
            }
            let mut options = UpdateOptions::discrete();
            options.tags.push(tag::HISTORY_MERGE);
            editor.update_with(options, mark_all_texts_dirty);
            if !hydration_reported.replace(true) {
                if let Some(on_hydrated) = latest.get().on_hydrated {
                    on_hydrated.call(editor.read(project_composer).wire);
                }
            }
            Cleanup::new(off_all(off))
        }),
    );
    use_layout_effect(
        (plain_text, special_mentions_allowed),
        with!((editor) move || {
            Cleanup::new(register_composer_special_mention(&editor, special_mentions_allowed, plain_text))
        }),
    );
    use_effect((), with!((field, typeahead_active) move || {
        let editor = &field.editor;
        let focused = field.clone();
        let arrow_typeahead = typeahead_active.clone();
        Cleanup::new(off_all([
            register_context_menu_undo_redo(editor),
            register_composer_ime_command_guard(editor),
            register_composer_soft_wrap_deletion(editor),
            register_composer_line_start_insertion(editor),
            register_composer_typeahead_modifier_guard(editor, &typeahead_active),
            register_composer_markdown_shortcuts(editor),
            register_composer_code_indent(editor, &typeahead_active),
            editor.on_command(FOCUS, Priority::Low, move |_| {
                if pointer_focus.replace(false) || focused.disabled.get() {
                    return false;
                }
                match update::selection() {
                    Some(selection) => update::set_selection(Some(selection.copy())),
                    None => focused.select_last_selection_or_end(),
                }
                false
            }),
            editor.on_command(BLUR, Priority::Low, move |_| {
                pointer_focus.set(false);
                false
            }),
            register_composer_enter(editor, ComposerEnterOptions {
                typeahead_active: typeahead_active.clone(),
                submit_on_enter: Box::new(move || latest.get().submit_on_enter),
                on_enter: Box::new(move || latest.get().on_enter),
            }),
            editor.on_command(KEY_ARROW_UP, Priority::High, move |event| {
                if arrow_typeahead() || has_modifier(event) || event.shift_key() {
                    return false;
                }
                let taken = is_composer_empty() && latest.get().on_arrow_up.call(());
                if taken {
                    event.prevent_default();
                }
                taken
            }),
        ]))
    }));
    use_effect((), with!((field) move || {
        let (plain, editable, flags) = (field.clone(), field.clone(), field.clone());
        Cleanup::new(register_composer_clipboard_commands(&field.editor, ComposerClipboardCommandState {
            plain_text: Box::new(move || plain.plain_text.get()),
            is_editable: Box::new(move || !editable.disabled.get() && editable.editor.is_editable()),
            markdown_parser_flags: Box::new(move || flags.markdown_parser_flags.get()),
        }))
    }));
    use_effect(disabled, with!((editor) move || {
        editor.set_editable(!disabled);
        if disabled {
            editor.update(|| update::set_selection(None));
        }
    }));

    let key_down = with!((editor) move |event: KeyboardEvent| {
        if event.default_prevented() || is_ime_composing(&event) {
            return;
        }
        if !move_selection_to_line_boundary(&event, &event.current::<HtmlElement>(), &editor) {
            if let Some(on_key_down) = &on_key_down {
                on_key_down.call(event);
            }
        }
    });
    let pressed = with!((editor) move |event: PointerEvent| {
        pointer_focus.set(true);
        pointer_down(&event, &editor);
    });
    let suggests = suggestions.as_ref().is_some_and(|suggestions| suggestions.enabled);
    let menus = suggestions.map(|suggestions| {
        let of = |slot: bool| ComposerSuggestions {
            enabled: suggests && suggestions.slot_menu_active == slot,
            ..suggestions.clone()
        };
        jsx! {
            <>
                <ComposerTypeaheadPlugin editor={&editor} suggestions={of(false)} active={typeahead} />
                <SlashSlotAutocompletePlugin editor={&editor} suggestions={of(true)} active={slot_typeahead} />
            </>
        }
    });
    let list = |text: &'static str| suggests.then_some(text);
    COMPOSER_PLAIN_TEXT.provide(plain_text, jsx! {
        <>
            <FocusRing
                offset={-2}
                ringTarget={focus_ring_target}
                enabled={focus_ring_enabled}
                data-flx="lexical.composer.lexical-composer-input.composer-inner.focus-ring"
            >
                <ContentEditable
                    editor={&editor}
                    className={cx![styles::editable, class_name]}
                    id={id}
                    tabIndex={tab_index}
                    onKeyDown={key_down}
                    onPointerDown={pressed}
                    onClick={with!((editor) move |event: MouseEvent| triple_click(&event, &editor))}
                    onContextMenu={with!((editor) move |event: MouseEvent| context_menu(&event, &editor))}
                    onFocus={on_focus}
                    onBlur={on_blur}
                    aria-label={aria_labelled_by.is_none().then(|| aria_label.unwrap_or_else(|| placeholder.clone()))}
                    aria-labelledby={aria_labelled_by}
                    aria-describedby={aria_described_by}
                    aria-errormessage={aria_error_message}
                    aria-invalid={aria_invalid}
                    aria-disabled={if disabled { "true" } else { "false" }}
                    aria-multiline="true"
                    aria-autocomplete={list("list").unwrap_or("none")}
                    aria-haspopup={list("listbox")}
                    aria-placeholder={&placeholder}
                    placeholder={jsx! {
                        <flx-lexical-composer-input-placeholder
                            className={cx!["flx-element", styles::placeholder]}
                            data-flx="lexical.composer.lexical-composer-input.composer-inner.placeholder"
                        >
                            {&placeholder}
                        </flx-lexical-composer-input-placeholder>
                    }}
                    data-channel-textarea="true"
                    data-composer-render-mode={if plain_text { "plain" } else { "rich" }}
                    data-flx="lexical.composer.lexical-composer-input.composer-inner.editable"
                />
            </FocusRing>
            <Decorators editor={&editor} />
            {menus}
            <SelectionFormattingToolbarPlugin editor={&editor} enabled={selection_toolbar && !plain_text} />
        </>
    })
}
