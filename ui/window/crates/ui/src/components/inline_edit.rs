// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/InlineEdit.tsx

use crate::utils::ime_composition_utils::is_ime_composing;
use crate::utils::Work;
use crate::FocusRing;
use base::text::{utf16_len, utf16_truncate};
use css::InlineEdit as styles;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Idle,
    Editing,
    Saving,
}

fn put_caret_at_end(element: &HtmlElement) {
    let Ok(range) = dom::document().create_range() else { return };
    let _ = range.select_node_contents(element);
    range.collapse_with_to_start(false);
    if let Ok(Some(selection)) = dom::window().get_selection() {
        let _ = selection.remove_all_ranges();
        let _ = selection.add_range(&range);
    }
}

/// `width` is the least width, as in CSS.
#[component]
pub fn InlineEdit(
    value: Str,
    on_save: Callback<String, Work>,
    prefix: Option<Str>,
    suffix: Option<Str>,
    placeholder: Option<Str>,
    max_length: Option<usize>,
    get_validation_error: Option<Callback<String, Option<Str>>>,
    class_name: Option<Str>,
    input_class_name: Option<Str>,
    button_class_name: Option<Str>,
    width: Option<Str>,
    allow_empty: bool,
) -> Node {
    let mode = use_state(|| Mode::Idle);
    let draft = use_state(|| value.to_string());
    let error = use_state(|| None::<Str>);
    let editable = use_ref(|| None::<HtmlElement>);
    use_effect((value.clone(), mode.get()), with!((value) move || {
        if mode.get() == Mode::Idle {
            draft.set(value.to_string());
        }
    }));
    let field_style = style! { "min-width" => width };
    let check = with!((get_validation_error) move |text: &str| {
        get_validation_error.as_ref().and_then(|check| check.call(text.to_owned()))
    });
    let can_save = with!((value, check) move |raw: &str| {
        let trimmed = raw.trim();
        trimmed == value.trim() || (trimmed.is_empty() && allow_empty) || (check(trimmed).is_none() && !trimmed.is_empty())
    });
    let start_edit = with!((value) move || {
        error.set(None);
        draft.set(value.to_string());
        mode.set(Mode::Editing);
    });
    use_effect(mode.get(), move || {
        let element = editable.get().filter(|_| mode.get() == Mode::Editing)?;
        element.set_text_content(Some(&draft.get()));
        // As in the source this frame is not called off.
        view::next_frame(move || {
            let _ = element.focus();
            put_caret_at_end(&element);
        });
        None::<()>
    });
    let cancel_edit = with!((value) move || {
        error.set(None);
        draft.set(value.to_string());
        mode.set(Mode::Idle);
    });
    // What was written when this was drawn: Escape gives up the draft, and the blur that follows still sees it.
    let written = draft.get();
    let save = with!((value, can_save, written) move || {
        let next = written.trim().to_owned();
        if !can_save(&next) {
            error.set(check(&next));
        } else if next == value.trim() {
            mode.set(Mode::Idle);
        } else {
            mode.set(Mode::Saving);
            error.set(None);
            let saving = on_save.call(next);
            view::spawn(async move {
                saving.await;
                mode.set(Mode::Idle);
            });
        }
    });
    let input = move |e: InputEvent| {
        let element: HtmlElement = e.current();
        let raw = element.text_content().unwrap_or_default();
        let mut next = raw.replace(['\r', '\n', '\t'], "");
        if let Some(most) = max_length.filter(|most| *most > 0 && utf16_len(&next) > *most) {
            next = utf16_truncate(&next, most).to_owned();
        }
        if next != raw {
            element.set_text_content(Some(&next));
            put_caret_at_end(&element);
        }
        error.set(None);
        draft.set(next);
    };
    let key_down = with!((save, cancel_edit) move |e: KeyboardEvent| {
        if is_ime_composing(&e) {
            return;
        }
        match e.key().as_str() {
            "Enter" => {
                e.prevent_default();
                e.stop_propagation();
                save();
            }
            "Escape" => {
                e.prevent_default();
                e.stop_propagation();
                cancel_edit();
                if let Some(element) = editable.get() {
                    let _ = element.blur();
                }
            }
            _ => {}
        }
    });
    let blur = move || {
        if can_save(&written) {
            save()
        } else {
            cancel_edit()
        }
    };
    let affix = |text: Option<Str>, data_flx: &'static str| {
        text.filter(|text| !text.is_empty())
            .map(|text| jsx! { <span className={cx![styles::inlineTextBase, styles::affix]} data-flx={data_flx}>{text}</span> })
    };
    if mode.get() == Mode::Idle {
        let has_value = !value.trim().is_empty();
        return jsx! {
            <div className={cx![styles::container, class_name]} data-flx="ui.inline-edit.container">
                <FocusRing offset={-2.0} data-flx="ui.inline-edit.focus-ring">
                    <button
                        type="button"
                        onClick={start_edit}
                        className={cx![styles::idleButton, (!has_value, styles::placeholder)]}
                        style={field_style}
                        data-flx="ui.inline-edit.idle-button.start-edit"
                    >
                        <span className={cx![styles::wrapper, button_class_name]} data-flx="ui.inline-edit.wrapper">
                            {affix(prefix, "ui.inline-edit.inline-text-base")}
                            <span className={cx![styles::inlineTextBase, styles::text, input_class_name]} data-flx="ui.inline-edit.inline-text-base--2">
                                {if has_value { Some(value) } else { placeholder }}
                            </span>
                            {affix(suffix, "ui.inline-edit.inline-text-base--3")}
                        </span>
                    </button>
                </FocusRing>
            </div>
        };
    }
    jsx! {
        <div className={cx![styles::container, class_name]} data-flx="ui.inline-edit.container--2">
            <div className={cx![styles::wrapper, button_class_name]} style={field_style} data-flx="ui.inline-edit.wrapper--2">
                {affix(prefix, "ui.inline-edit.inline-text-base--4")}
                <div
                    ref={editable}
                    className={cx![styles::inlineTextBase, styles::text, styles::editable, input_class_name]}
                    contentEditable="plaintext-only"
                    onInput={input}
                    onKeyDown={key_down}
                    onBlur={blur}
                    data-placeholder={placeholder.unwrap_or_default()}
                    role="textbox"
                    tabIndex={0}
                    data-flx="ui.inline-edit.inline-text-base.editable-input"
                />
                {affix(suffix, "ui.inline-edit.inline-text-base--5")}
            </div>
            {error.get().filter(|error| !error.is_empty()).map(|error| jsx! {
                <span className={styles::error} data-flx="ui.inline-edit.error--2">{error}</span>
            })}
        </div>
    }
}
