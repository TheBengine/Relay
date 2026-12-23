// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/form/FormInput.tsx

use crate::character_counter::CharacterCountAnnouncer;
use crate::utils::auto_resizing_textarea::TextareaAutosize;
use crate::utils::password_manager_autocomplete::{
    password_manager_ignore_attributes, should_apply_password_manager_ignore_attributes,
};
use crate::FocusRing;
use base::numbers::number;
use base::text::utf16_len;
use base::tr;
use css::{FormInput as styles, FormSurface as surface_styles, ThemeScroller as scroller_styles};
use icons::{EyeIcon, EyeSlashIcon};
use view::prelude::*;
use view::web::HtmlInputElement;
use view::Attr;

#[component]
fn FieldSet(
    label: Node,
    label_right: Node,
    children: Node,
    error: Option<Str>,
    error_id: Option<Str>,
    footer: Node,
    html_for: Str,
) -> Node {
    jsx! {
        <fieldset className={styles::fieldset} data-flx="ui.form.input.field-set.fieldset">
            {(!label.is_empty()).then(|| jsx! {
                <div className={styles::labelContainer} data-flx="ui.form.input.field-set.label-container">
                    <label htmlFor={html_for} className={styles::label} data-flx="ui.form.input.field-set.label">{label}</label>
                    {label_right}
                </div>
            })}
            <div className={styles::inputGroup} data-flx="ui.form.input.field-set.input-group">
                {children}
                {error.map(|error| jsx! {
                    <span id={error_id} className={styles::errorText} role="alert" data-flx="ui.form.input.field-set.error-text">{error}</span>
                })}
            </div>
            {footer}
        </fieldset>
    }
}

fn is_given(attrs: &Attrs, name: &str) -> bool {
    !matches!(attrs.get(name), None | Some(Attr::None))
}

/// The attributes that tie a field to its name and its error, and the id of the error.
fn described(rest: &Attrs, id: &Str, has_label: bool, error: bool) -> (Attrs, Option<Str>) {
    let text = |name: &str| rest.text(name).filter(|text| !text.is_empty());
    let error_id = error.then(|| Str::from(format!("{id}-error")));
    let has_name = has_label || text("aria-label").is_some() || text("aria-labelledby").is_some();
    let placeholder = text("placeholder").filter(|text| !has_name && !text.trim().is_empty());
    let described_by = match (text("aria-describedby"), error_id.clone()) {
        (Some(own), Some(error)) => Some(format!("{own} {error}").into()),
        (own, error) => own.or(error),
    };
    let attrs = Attrs::new()
        .set("id", id)
        .set("aria-label", rest.text("aria-label").or(placeholder))
        .set("aria-describedby", described_by);
    (attrs, error_id)
}

/// What `render_input` is given: `<input {..input_props} class={input_class_name} />` is the usual field.
#[derive(Clone)]
pub struct RenderInputArgs {
    /// Refs, the one given to [`Input`] too, are among them.
    pub input_props: Attrs,
    pub input_class_name: Str,
    pub default_input: Node,
}

/// Other attributes, handlers and `ref` reach the `<input>`.
#[component]
pub fn Input(
    error: Option<Str>,
    footer: Node,
    label: Node,
    label_right: Node,
    r#type: Option<Str>,
    left_element: Node,
    right_element: Node,
    left_icon: Node,
    right_icon: Node,
    class_name: Option<Str>,
    render_input: Option<Callback<RenderInputArgs, Node>>,
    disabled: bool,
    read_only: Option<bool>,
    /// The value never becomes an attribute that others could read.
    sensitive: bool,
    #[rest] rest: Attrs,
) -> Node {
    let error = error.filter(|error| !error.is_empty());
    let show_password = use_state(|| false);
    let revision = use_state(|| 0u32);
    let is_password_type = r#type.as_deref() == Some("password");
    let auto_complete = rest.text("autocomplete");
    let is_credential_field = is_password_type || auto_complete.as_deref() == Some("one-time-code");
    let has_value = is_given(&rest, "value");
    let keeps_value_out_of_dom = (sensitive || is_credential_field) && has_value;
    let input = use_ref(|| None::<HtmlElement>);
    let input_wrapper = use_ref(|| None::<HtmlElement>);
    let generated_id = use_id();
    let id = rest.text("id").unwrap_or(generated_id);
    let (own, error_id) = described(&rest, &id, !label.is_empty(), error.is_some());

    let value = rest.text("value").unwrap_or_default();
    use_layout_effect(Always, move || {
        let Some(input) = input.get().filter(|_| keeps_value_out_of_dom) else { return };
        let input: HtmlInputElement = input.unchecked_into();
        if *value != input.value() {
            input.set_value(&value);
        }
    });
    let on_change = rest.handler("change");
    let read_only = read_only.unwrap_or(has_value && on_change.is_none());
    let mut input_props = rest.clone();
    if should_apply_password_manager_ignore_attributes(r#type.as_deref(), auto_complete.as_deref()) {
        input_props = input_props.merge(password_manager_ignore_attributes());
    }
    if keeps_value_out_of_dom {
        revision.get();
        input_props = input_props.without(&["value"]).on("change", move |e: AnyEvent| {
            if let Some(on_change) = &on_change {
                on_change.call(e.fired());
            }
            revision.update(|revision| *revision += 1);
        });
    }
    let shown_type = if is_password_type && show_password.get() { Some("text".into()) } else { r#type };
    input_props = input_props
        .merge(own)
        .set("disabled", disabled)
        .set("readonly", read_only)
        .set("type", shown_type)
        .set("aria-invalid", if error.is_some() { Some("true".into()) } else { rest.text("aria-invalid") })
        .refer(input);

    let has_left_element = !left_element.is_empty();
    let has_right_element = is_password_type || !right_element.is_empty() || !right_icon.is_empty();
    let input_class_name = cx![
        surface_styles::surface,
        styles::input,
        styles::minHeight,
        (has_right_element, styles::hasRightElement),
        (!left_icon.is_empty() || has_left_element, styles::hasLeftIcon),
        (has_left_element, styles::hasLeftElement),
        if error.is_some() { styles::error } else { styles::focusable },
        class_name,
    ];
    let default_input = jsx! {
        <input data-flx="ui.form.input.default-input.input" {..input_props.clone()} className={input_class_name.clone()} />
    };
    let rendered_input = match render_input {
        Some(render) => render.call(RenderInputArgs { input_props, input_class_name, default_input }),
        None => default_input,
    };
    let is_shown = show_password.get();
    let field = jsx! {
        <FocusRing
            focusTarget={input}
            ringTarget={input_wrapper}
            offset={-2.0}
            enabled={!disabled}
            data-flx="ui.form.input.focus-decorated-input.focus-ring"
        >
            <div ref={input_wrapper} className={styles::inputWrapper} data-flx="ui.form.input.input-content.input-wrapper">
                {has_left_element.then(|| jsx! {
                    <div className={styles::leftElement} data-flx="ui.form.input.input-content.left-element">{left_element}</div>
                })}
                {(!left_icon.is_empty() && !has_left_element).then(|| jsx! {
                    <div className={styles::leftIcon} data-flx="ui.form.input.input-content.left-icon">{left_icon}</div>
                })}
                {rendered_input}
                {is_password_type.then(|| jsx! {
                    <button
                        type="button"
                        className={styles::passwordToggle}
                        tabIndex={-1}
                        onMouseDown={|e: MouseEvent| e.prevent_default()}
                        onClick={move || show_password.set(!is_shown)}
                        aria-label={if is_shown { tr!("Hide password") } else { tr!("Show password") }}
                        data-flx="ui.form.input.input-content.password-toggle.button"
                    >
                        {if is_shown {
                            jsx!(<EyeSlashIcon size={18} weight="fill" data-flx="ui.form.input.input-content.eye-slash-icon" />)
                        } else {
                            jsx!(<EyeIcon size={18} weight="fill" data-flx="ui.form.input.input-content.eye-icon" />)
                        }}
                    </button>
                })}
                {(!is_password_type && !right_icon.is_empty()).then(|| jsx! {
                    <div className={styles::rightIcon} data-flx="ui.form.input.input-content.right-icon">{right_icon}</div>
                })}
                {(!is_password_type && !right_element.is_empty()).then(|| jsx! {
                    <div className={styles::rightElement} data-flx="ui.form.input.input-content.right-element">{right_element}</div>
                })}
            </div>
        </FocusRing>
    };
    if label.is_empty() {
        return jsx! {
            <div className={styles::inputContainer} data-flx="ui.form.input.input-container">
                {field}
                {error.map(|error| jsx! {
                    <span id={error_id} className={styles::errorText} role="alert" data-flx="ui.form.input.error-text">{error}</span>
                })}
                {footer}
            </div>
        };
    }
    jsx! {
        <FieldSet error={error} footer={footer} label={label} labelRight={label_right} htmlFor={id} errorId={error_id}>
            {field}
        </FieldSet>
    }
}

/// Class and style that are given are left out, as the source leaves them out.
/// Other attributes, handlers and `ref` reach the `<textarea>`.
#[component]
pub fn Textarea(
    error: Option<Str>,
    footer: Node,
    label: Node,
    #[default(2.0)] min_rows: f64,
    #[default(10.0)] max_rows: f64,
    rows: Option<u32>,
    show_character_count: bool,
    max_length: Option<u32>,
    value: Option<Str>,
    action_button: Node,
    disabled: bool,
    on_height_change: Option<Callback<(f64, f64)>>,
    #[rest] rest: Attrs,
) -> Node {
    let error = error.filter(|error| !error.is_empty());
    let textarea = use_ref(|| None::<HtmlElement>);
    let generated_id = use_id();
    let id = rest.text("id").unwrap_or(generated_id);
    let (own, error_id) = described(&rest, &id, !label.is_empty(), error.is_some());
    let invalid = if error.is_some() { Some("true".into()) } else { rest.text("aria-invalid") };
    let current_length = value.as_deref().map_or(0, utf16_len);
    let counter = max_length.filter(|max| show_character_count && *max > 0).map(|max| jsx! { <>
        <span className={styles::characterCount} aria-hidden="true" data-flx="ui.form.input.character-counter.character-count">
            {number(current_length as f64)}"/"{number(f64::from(max))}
        </span>
        <CharacterCountAnnouncer currentLength={current_length as i64} maxLength={i64::from(max)} />
    </> });
    let label_right = jsx! {
        <div className={styles::labelContainerWithGap} data-flx="ui.form.input.label-right.label-container-with-gap">
            {counter}
            {action_button}
        </div>
    };
    let attrs = Attrs::new()
        .set("data-flx", "ui.form.input.simple-textarea.error")
        .merge(rest.without(&["style"]))
        .merge(password_manager_ignore_attributes())
        .merge(own)
        .set("aria-invalid", invalid.unwrap_or("false".into()))
        .set("maxlength", max_length)
        .set("value", value)
        .set("disabled", disabled)
        .set("class", cx![
            surface_styles::surface,
            styles::input,
            scroller_styles::scroller,
            scroller_styles::scrollerTextarea,
            if error.is_some() { styles::error } else { styles::focusable },
        ])
        .refer(textarea);
    jsx! {
        <FieldSet error={error} errorId={error_id} footer={footer} label={label} labelRight={label_right} htmlFor={id}>
            <FocusRing focusTarget={textarea} ringTarget={textarea} offset={-2.0} enabled={!disabled} data-flx="ui.form.input.textarea.focus-ring">
                <TextareaAutosize minRows={min_rows} maxRows={max_rows} rows={rows} onHeightChange={on_height_change} {..attrs} />
            </FocusRing>
        </FieldSet>
    }
}
