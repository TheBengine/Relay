// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/search/LexicalSearchInput.tsx

//! The field a search is written in. How a query is read comes in as `tokenize`.

use super::search_editor_model::*;
use super::search_token_node::SearchTokenizer;
use crate::composer::composer_ime::is_ime_composing;
use crate::core::commands::*;
use crate::core::dom_selection;
use crate::core::editor::Editor;
use crate::core::field::{use_editor, ContentEditable};
use crate::core::history;
use crate::core::plain_text as plain_text_field;
use crate::core::theme::Theme;
use crate::core::update::{self, tag, UpdateOptions};
use crate::core::wide::Wide;
use crate::lexical_undo_redo_registry::register_context_menu_undo_redo;
use css::LexicalSearchInput as styles;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use view::dom::{client_x, client_y};
use view::prelude::*;
use view::web::{ClipboardEvent, DataTransfer, DragEvent, Element, Event, HtmlElement, InputEvent, Node as DomNode};

const SEARCH_SELECTION_REQUEST_TAG: &str = "search-selection-request";
const TOUCH_TAP_MAX_DURATION_MS: f64 = 450.0;
const TOUCH_TAP_MAX_MOVEMENT_PX: f64 = 10.0;
const SEARCH_HISTORY_MERGE_DELAY_MS: f64 = 1000.0;
const SEARCH_HISTORY_MAX_DEPTH: usize = 100;
const COMPOSITION_EMITTED_VALUE_LIMIT: usize = 64;
const THEME: Theme = Theme { paragraph: styles::paragraph, text: None };

struct TouchPointerOrigin {
    pointer_id: i32,
    x: f64,
    y: f64,
    time: f64,
}
impl TouchPointerOrigin {
    fn new(event: &web::PointerEvent) -> Self {
        Self { pointer_id: event.pointer_id(), x: client_x(event), y: client_y(event), time: event.time_stamp() }
    }
    fn is_tap(&self, up: &web::PointerEvent) -> bool {
        self.pointer_id == up.pointer_id()
            && up.time_stamp() - self.time <= TOUCH_TAP_MAX_DURATION_MS
            && (client_x(up) - self.x).hypot(client_y(up) - self.y) <= TOUCH_TAP_MAX_MOVEMENT_PX
    }
}

/// What the field and the component around it know of each other.
struct SearchField {
    editor: Editor,
    tokenize: SearchTokenizer,
    value: RefCell<Wide>,
    selection: Cell<SearchSelectionRange>,
    requested_selection: Cell<Option<SearchSelectionRange>>,
    /// A value from outside that waits until the input method is done.
    pending_external_value: RefCell<Option<Wide>>,
    /// Values told while an input method writes; they come back as `value` and are not news.
    composition_emitted_values: RefCell<Vec<Wide>>,
    on_value_change: RefCell<Callback<Wide>>,
    autocomplete_open: Cell<bool>,
    focused: Cell<bool>,
}

fn paste_transfer(event: &Event) -> Option<DataTransfer> {
    if let Some(event) = event.dyn_ref::<ClipboardEvent>() {
        return event.clipboard_data();
    }
    if let Some(event) = event.dyn_ref::<InputEvent>() {
        return event.data_transfer();
    }
    event.dyn_ref::<DragEvent>()?.data_transfer()
}

fn paste(event: &Event) -> bool {
    let Some(transfer) = paste_transfer(event) else { return false };
    let read = |kind: &str| transfer.get_data(kind).ok().filter(|text| !text.is_empty());
    let text = read("text/plain").or_else(|| read("text/uri-list")).unwrap_or_default();
    if !insert_search_text(&text.into()) {
        return false;
    }
    event.prevent_default();
    update::add_tag(tag::PASTE);
    true
}

impl SearchField {
    fn register_updates(self: &Rc<Self>) -> Off {
        let field = self.clone();
        off_all([
            register_search_chip_transform(&self.editor, self.tokenize.clone()),
            self.editor.on_update(move |update| {
                let (query, selection) = update.state.read(None, || (get_search_query(), get_selection_range()));
                if let Some(selection) = selection {
                    field.selection.set(selection);
                }
                if !update.tags.contains(SEARCH_SELECTION_REQUEST_TAG) {
                    field.requested_selection.set(None);
                }
                if query == *field.value.borrow() {
                    return;
                }
                field.record_composition_value(&query);
                let tell = field.on_value_change.borrow().clone();
                tell.call(query);
            }),
            self.editor.on_command(PASTE, Priority::High, paste),
        ])
    }

    fn record_composition_value(&self, query: &Wide) {
        let mut emitted = self.composition_emitted_values.borrow_mut();
        if !self.editor.is_composing() || emitted.last() == Some(query) {
            return;
        }
        emitted.push(query.clone());
        if emitted.len() > COMPOSITION_EMITTED_VALUE_LIMIT {
            emitted.remove(0);
        }
    }

    fn register_keys(self: &Rc<Self>) -> Off {
        let arrow = || {
            let field = self.clone();
            move |event: &web::KeyboardEvent| {
                let is_for_menu = !is_ime_composing(event) && field.autocomplete_open.get();
                if is_for_menu {
                    event.prevent_default();
                }
                is_for_menu
            }
        };
        let tokenize = self.tokenize.clone();
        off_all([
            self.editor.on_command(KEY_ENTER, Priority::High, |event| {
                let Some(event) = event else { return true };
                let is_taken = !is_ime_composing(event);
                if is_taken {
                    event.prevent_default();
                }
                is_taken
            }),
            self.editor.on_command(KEY_ARROW_UP, Priority::High, arrow()),
            self.editor.on_command(KEY_ARROW_DOWN, Priority::High, arrow()),
            self.editor.on_command(DELETE_CHARACTER, Priority::High, move |is_backward| {
                delete_search_chip_at_caret(!is_backward, &tokenize)
            }),
        ])
    }

    /// The value the component is given: another one than the field holds replaces its text.
    fn accept(self: &Rc<Self>, next: Wide) {
        if !self.editor.is_composing() {
            return self.apply(next);
        }
        let is_own = self.composition_emitted_values.borrow().contains(&next);
        self.pending_external_value.replace((!is_own).then_some(next));
    }

    fn apply(self: &Rc<Self>, next: Wide) {
        let requested = self.requested_selection.get();
        let field = self.clone();
        let mut options = UpdateOptions::discrete();
        if self.editor.read_latest(get_search_query) == next {
            let Some(requested) = requested else { return };
            options.tags.push(tag::HISTORIC);
            self.editor.update_with(options, move || {
                apply_search_selection_range(requested);
                field.leave_page_selection_unless_focused();
            });
        } else {
            let selection = requested.unwrap_or(self.selection.get());
            options.tags.push("replace-search-document");
            self.editor.update_with(options, move || {
                replace_search_document_from_query(&next, Some(selection), &field.tokenize);
                field.leave_page_selection_unless_focused();
            });
        }
        self.requested_selection.set(None);
    }

    fn leave_page_selection_unless_focused(&self) {
        if !self.focused.get() {
            update::add_tag(tag::SKIP_DOM_SELECTION);
        }
    }

    fn register_composition_end(self: &Rc<Self>) -> Off {
        let field = self.clone();
        self.editor.on_command(COMPOSITION_END, Priority::High, move |_| {
            let field = field.clone();
            view::queue_microtask(move || {
                let pending = field.pending_external_value.take();
                field.composition_emitted_values.take();
                if let Some(value) = pending {
                    field.apply(value);
                }
            });
            false
        })
    }

    /// A press beside the text puts the caret at its end.
    fn place(&self, target: Option<&Element>) -> bool {
        let Some((root, target)) = self.editor.root_element().zip(target) else { return false };
        let target: &DomNode = target;
        if !root.is_same_node(Some(target)) && root.contains(Some(target)) {
            return false;
        }
        self.editor.update_with(UpdateOptions::discrete(), || select_offset(get_search_query().len()));
        self.editor.focus(None, false);
        true
    }
}

/// What the search around the field can ask of it, like an `<input>`.
#[derive(Clone)]
pub struct LexicalSearchInputHandle(Rc<SearchField>);

impl PartialEq for LexicalSearchInputHandle {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl LexicalSearchInputHandle {
    pub fn value(&self) -> Wide {
        self.0.value.borrow().clone()
    }
    pub fn selection(&self) -> SearchSelectionRange {
        self.0.selection.get()
    }
    pub fn focus(&self) {
        self.0.editor.focus(None, false);
    }
    pub fn blur(&self) {
        self.0.editor.blur();
    }
    pub fn select(&self) {
        let end = self.0.value.borrow().len();
        self.set_selection_range(0, end, SearchSelectionDirection::Forward);
    }
    pub fn set_selection_range(&self, start: i32, end: i32, direction: SearchSelectionDirection) {
        let end = end.max(0);
        let start = start.max(0).min(end);
        let direction = if start == end { SearchSelectionDirection::None } else { direction };
        let range = SearchSelectionRange { start, end, direction };
        self.0.requested_selection.set(Some(range));
        let tags = vec![tag::HISTORIC, SEARCH_SELECTION_REQUEST_TAG];
        let options = UpdateOptions { tags, ..UpdateOptions::discrete() };
        self.0.editor.update_with(options, move || apply_search_selection_range(range));
    }
    pub fn editor(&self) -> &Editor {
        &self.0.editor
    }
}

#[component]
pub fn LexicalSearchInput(
    value: Wide,
    placeholder: Str,
    class_name: Option<Str>,
    role: Option<Str>,
    is_autocomplete_open: bool,
    /// Read once, when the field is first shown.
    tokenize: SearchTokenizer,
    input_ref: Callback<Option<LexicalSearchInputHandle>>,
    on_value_change: Callback<Wide>,
    on_key_down: Option<Callback<KeyboardEvent>>,
    on_focus: Callback,
    on_blur: Callback,
    on_mouse_down: Callback,
    aria_props: Attrs,
) -> Node {
    let editor = use_editor(THEME, true, with!((value, tokenize) move || {
        replace_search_document_from_query(&value, None, &tokenize);
        update::set_selection(None);
    }));
    let field = use_memo((), || {
        Rc::new(SearchField {
            editor: editor.clone(),
            tokenize,
            value: RefCell::new(value.clone()),
            selection: Cell::new(SearchSelectionRange::caret(value.len())),
            requested_selection: Cell::default(),
            pending_external_value: RefCell::default(),
            composition_emitted_values: RefCell::default(),
            on_value_change: RefCell::new(on_value_change.clone()),
            autocomplete_open: Cell::default(),
            focused: Cell::default(),
        })
    });
    field.value.replace(value.clone());
    field.on_value_change.replace(on_value_change);
    field.autocomplete_open.set(is_autocomplete_open);
    let shell = use_ref(|| None::<HtmlElement>);
    let editable = use_ref(|| None::<HtmlElement>);
    let touch = use_ref(|| None::<TouchPointerOrigin>);

    use_layout_effect((), with!((editor) move || Cleanup::new(plain_text_field::register(&editor))));
    use_layout_effect((), with!((editor) move || {
        Cleanup::new(off_all([
            history::register_with_depth(&editor, SEARCH_HISTORY_MERGE_DELAY_MS, SEARCH_HISTORY_MAX_DEPTH),
            register_context_menu_undo_redo(&editor),
            editor.on_root(move |root, _| {
                editable.set(root.cloned());
                None
            }),
        ]))
    }));
    use_layout_effect((), with!((field) move || {
        input_ref.call(Some(LexicalSearchInputHandle(field)));
        Cleanup::new(move || input_ref.call(None))
    }));
    use_layout_effect((), with!((field) move || Cleanup::new(field.register_updates())));
    use_effect((), with!((field) move || Cleanup::new(field.register_keys())));
    use_layout_effect(value.clone(), with!((field) move || dom_selection::while_drawn(|| field.accept(value))));
    use_layout_effect((), with!((field) move || Cleanup::new(field.register_composition_end())));

    let pressed = with!((field) move |event: PointerEvent| {
        on_mouse_down.run();
        let native = event.native();
        if !native.is_primary() || native.button() != 0 {
            return;
        }
        if native.pointer_type() == "touch" {
            touch.set(Some(TouchPointerOrigin::new(native)));
        } else if field.place(event.target_element().as_ref()) {
            event.prevent_default();
        }
    });
    let released = with!((field) move |event: PointerEvent| {
        let is_tap = touch.take().is_some_and(|origin| origin.is_tap(event.native()));
        if is_tap && field.place(event.target_element().as_ref()) {
            event.prevent_default();
        }
    });
    let focused = with!((field) move || {
        field.focused.set(true);
        on_focus.run();
    });
    let blurred = move || {
        field.focused.set(false);
        on_blur.run();
    };
    let name = "lexical.search.lexical-search-input.search-editor-inner";
    jsx! {
        <FocusRing offset={-2} focusTarget={editable} ringTarget={shell} data-flx={format!("{name}.focus-ring")}>
            <flx-lexical-search-input
                ref={shell}
                className={cx!["flx-element", styles::editorShell]}
                onPointerDown={pressed}
                onPointerUp={released}
                onPointerCancel={move || touch.set(None)}
                data-flx={format!("{name}.editor-shell.mouse-down")}
            >
                <ContentEditable
                    editor={editor}
                    className={cx![styles::editable, class_name]}
                    role={role.unwrap_or_else(|| "combobox".into())}
                    aria-multiline="false"
                    spellCheck="false"
                    onKeyDown={on_key_down}
                    onFocus={focused}
                    onBlur={blurred}
                    aria-label={&placeholder}
                    barePlaceholder={true}
                    placeholder={jsx! {
                        <span className={styles::placeholder} data-flx={format!("{name}.placeholder")}>
                            {&placeholder}
                        </span>
                    }}
                    data-flx={format!("{name}.editable.key-down")}
                    {..aria_props}
                />
            </flx-lexical-search-input>
        </FocusRing>
    }
}
