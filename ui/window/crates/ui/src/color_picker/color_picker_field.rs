// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/form/ColorPickerField.tsx

use super::interactions::{use_focus_ring, use_hover, use_press};
use super::popover::{Dialog, Popover};
use super::ColorPickerPopover;
use crate::i18n::Trans;
use crate::utils::password_manager_autocomplete::password_manager_ignore_attributes;
use base::tr;
use css::{ColorPickerField as styles, FormSurface as surface_styles};
use icons::EyedropperIcon;
use ui_base::focus_ring::FocusRing;
use ui_base::utils::js;
use view::prelude::*;
use view::web::{CanvasRenderingContext2d, Element, HtmlCanvasElement};

const NO_COLOR_CSS: &str = "var(--text-chat)";

fn hex_to_number(hex: &str) -> Option<u32> {
    u32::from_str_radix(hex.strip_prefix('#')?, 16).ok()
}
fn number_to_hex(n: u32) -> String {
    format!("#{:06X}", n & 0xff_ffff)
}

/// `#RRGGBB` as a number; the browser is asked about everything else CSS knows.
fn parse_color(input: &str) -> Option<u32> {
    let raw = js::trim(input);
    if let Some(digits) = raw.strip_prefix('#') {
        if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let digits = match digits.len() {
            3 | 4 => digits.chars().flat_map(|digit| [digit, digit]).take(6).collect(),
            6 | 8 => digits.chars().take(6).collect::<String>(),
            _ => return None,
        };
        return u32::from_str_radix(&digits, 16).ok();
    }
    let canvas: HtmlCanvasElement = dom::document().create_element("canvas").ok()?.unchecked_into();
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.unchecked_into();
    // What is no colour leaves the one from before.
    let read = |before: &str| {
        context.set_fill_style_str(before);
        context.set_fill_style_str(raw);
        context.fill_style().as_string().unwrap_or_default()
    };
    let parsed = read("#000");
    if parsed == "#000000" && read("#123456") == "#123456" {
        return None;
    }
    if let Some(found) = js::matches(&parsed, "^rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)").first() {
        let part = |n| found.group(n).parse::<u32>().unwrap_or(0).min(255);
        return Some(part(1) << 16 | part(2) << 8 | part(3));
    }
    hex_to_number(&parsed).filter(|_| parsed.len() == 7)
}

fn relative_luminance(num: u32) -> f64 {
    let linear = |shift: u32| {
        let channel = f64::from(num >> shift & 0xff) / 255.0;
        if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
}

/// White or black, whichever is easier to see on it. `None` is the colour of the text.
fn best_icon_color_for(background: Option<u32>) -> &'static str {
    let is_white = match background {
        None => dom::document().document_element().is_some_and(|page| page.class_list().contains("theme-light")),
        Some(num) => {
            let luminance = relative_luminance(num);
            1.05 / (luminance + 0.05) >= (luminance + 0.05) / 0.05
        }
    };
    if is_white { "#FFFFFF" } else { "#000000" }
}

/// A colour as a number, to type or to pick.
#[component]
pub fn ColorPickerField(
    label: Option<Str>,
    description: Option<Str>,
    value: u32,
    on_change: Callback<u32>,
    disabled: bool,
    class_name: Option<Str>,
    default_value: Option<u32>,
    is_default_value: bool,
    on_reset: Option<Callback<()>>,
    description_class_name: Option<Str>,
) -> Node {
    let container = use_ref(|| None::<Element>);
    let effective_value = default_value.filter(|_| is_default_value).unwrap_or(value);
    let input_value = use_state(|| number_to_hex(effective_value));
    let show_error = use_state(|| false);
    let popout_open = use_state(|| false);
    let is_open = popout_open.get();
    use_effect((effective_value, is_open), move || {
        if !is_open {
            input_value.set(number_to_hex(effective_value));
            show_error.set(false);
        }
    });
    let typed = input_value.get();
    let commit_from_text = with!((on_change, typed) move || {
        let Some(parsed) = parse_color(&typed) else {
            show_error.set(true);
            input_value.set(number_to_hex(effective_value));
            return;
        };
        if parsed != effective_value {
            on_change.call(parsed);
        }
        input_value.set(number_to_hex(parsed));
        show_error.set(false);
    });
    let handle_input_key_down = with!((commit_from_text) move |event: KeyboardEvent| {
        if event.key() == "Enter" {
            event.prevent_default();
            commit_from_text();
            let swatch = container.get().and_then(|container| container.query_selector("button[data-role=\"swatch\"]").ok().flatten());
            if let Some(swatch) = swatch.and_then(|swatch| swatch.dyn_into::<HtmlElement>().ok()) {
                let _ = swatch.focus();
            }
        }
    });
    let handle_color_change = with!((on_change) move |color: Str| {
        if let Some(parsed) = parse_color(&color) {
            on_change.call(parsed);
            input_value.set(number_to_hex(parsed));
            show_error.set(false);
        }
    });
    let handle_reset = move || {
        match &on_reset {
            Some(on_reset) => on_reset.call(()),
            None => on_change.call(0),
        }
        input_value.set(number_to_hex(default_value.unwrap_or(0)));
        show_error.set(false);
        popout_open.set(false);
    };

    let swatch = use_ref(|| None::<Element>);
    let (is_pressed, press) = use_press(disabled, move || popout_open.toggle());
    let (focus_state, focus_attributes) = use_focus_ring();
    let hover = use_hover(disabled);
    let (swatch_id, dialog_id) = (use_id(), use_id());
    let background = (default_value.is_some() || value != 0).then_some(effective_value);
    let background_css: Str = background.map_or(NO_COLOR_CSS.into(), |background| number_to_hex(background).into());
    let class = cx![styles::input, show_error.get().then_some(styles::inputError)];
    let default_description = jsx!(<Trans>{tr!("Type a colour (hex, rgb(), hsl(), or name) or use the picker.")}</Trans>);
    jsx! {
        <FocusRing within offset={-2.0} enabled={!disabled} data-flx="ui.form.color-picker-field.focus-ring">
            <fieldset ref={container} className={cx![styles::fieldset, class_name]} data-flx="ui.form.color-picker-field.fieldset">
                {label.filter(|label| !label.is_empty()).map(|label| jsx!(
                    <div className={styles::labelContainer} data-flx="ui.form.color-picker-field.label-container">
                        <legend className={styles::label} data-flx="ui.form.color-picker-field.label">{label}</legend>
                    </div>
                ))}
                <div className={styles::inputContainer} data-flx="ui.form.color-picker-field.input-container">
                    <div className={cx![styles::inputWrapper, surface_styles::surface]} data-flx="ui.form.color-picker-field.input-wrapper">
                        <input type="text" data-flx="ui.form.color-picker-field.input.text" {..password_manager_ignore_attributes()}
                            value={typed} onBlur={move || commit_from_text()} onKeyDown={handle_input_key_down}
                            onChange={move |event: InputEvent| {
                                input_value.set(event.value());
                                show_error.set(false);
                            }}
                            placeholder="#000000, rgb(...), red" maxLength={64} disabled={disabled} className={class}
                            aria-label={tr!("Colour value")} aria-invalid={if show_error.get() { "true" } else { "false" }}
                        />
                        <div className={styles::divider} data-flx="ui.form.color-picker-field.divider" />
                        <button {..press.chain(focus_attributes).chain(hover).merge(focus_state)} ref={swatch} id={&swatch_id} type="button"
                            tabIndex={(!disabled).then_some(0)} data-role="swatch" className={styles::swatchButton}
                            style={style! { "background-color" => background_css }} aria-label={tr!("Open colour picker")}
                            aria-expanded={if is_open { "true" } else { "false" }} aria-controls={is_open.then_some(&dialog_id)}
                            disabled={disabled} data-disabled={disabled.then_some("true")} data-rac=""
                            data-pressed={(is_pressed || is_open).then_some("true")} data-flx="ui.form.color-picker-field.swatch"
                        >
                            <EyedropperIcon size="1.125rem" weight="fill" style={style! { "color" => best_icon_color_for(background) }}
                                className={styles::swatchIcon} data-flx="ui.form.color-picker-field.swatch-icon"
                            />
                        </button>
                        <Popover isOpen={is_open} onClose={move || popout_open.set(false)} trigger={swatch} labelledBy={&swatch_id}
                            className={styles::popover} data-flx="ui.form.color-picker-field.popover"
                        >
                            <Dialog className={styles::dialog} id={&dialog_id} aria-label={tr!("Colour picker")}
                                data-flx="ui.form.color-picker-field.dialog"
                            >
                                <ColorPickerPopover color={number_to_hex(effective_value)} onChange={handle_color_change} onReset={handle_reset} />
                            </Dialog>
                        </Popover>
                    </div>
                    <p className={cx![styles::description, description_class_name]} data-flx="ui.form.color-picker-field.description">
                        {description.map_or(default_description, IntoNode::into_node)}
                    </p>
                    {show_error.get().then(|| jsx!(
                        <p className={styles::errorText} data-flx="ui.form.color-picker-field.error-text">
                            <Trans>{tr!("That doesn't look like a valid colour. Try hex, rgb(), hsl(), or a CSS colour name.")}</Trans>
                        </p>
                    ))}
                </div>
            </fieldset>
        </FocusRing>
    }
}
