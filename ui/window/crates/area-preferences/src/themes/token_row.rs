// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/TokenRow.tsx

use super::css_variables::{css_color_string_to_hex, strip_css_color_priority};
use super::token_groups::humanize_variable_name;
use base::tr;
use css::{FormSurface, TokenRow as styles};
use icons::{ArrowCounterClockwiseIcon, Weight};
use ui::color_picker::ColorSwatch;
use ui::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// Enter does what leaving the field does.
fn leave_on_enter(event: KeyboardEvent) {
    if event.key() == "Enter" {
        event.prevent_default();
        let _ = event.current::<HtmlElement>().blur();
    }
}

/// What is typed, until the value becomes another one.
fn use_draft(value: Str) -> State<Str> {
    let draft = use_state(|| value.clone());
    use_effect(value.clone(), move || draft.set(value));
    draft
}

#[component]
fn ColorControl(label: Str, current_value: Str, default_value: Str, on_change: Callback<Option<Str>>) -> Node {
    let color = if current_value.is_empty() { default_value.clone() } else { current_value };
    let hex = use_memo(color.clone(), || css_color_string_to_hex(&color).map(Str::from));
    let placeholder = use_memo(default_value.clone(), || css_color_string_to_hex(&default_value).map(Str::from).unwrap_or(default_value));
    let shown = hex.clone().unwrap_or_else(|| color.clone());
    let draft = use_draft(shown.clone());
    let css_color = strip_css_color_priority(&color);
    let css_color = if css_color.is_empty() { "transparent" } else { css_color }.to_owned();
    let commit = with!((on_change, hex) move || {
        let typed = draft.get();
        let typed = typed.trim();
        if typed.is_empty() {
            return on_change.call(None);
        }
        match css_color_string_to_hex(typed) {
            None => draft.set(shown.clone()),
            Some(next) if hex.as_ref().is_some_and(|hex| **hex == *next) => draft.set(next.into()),
            Some(next) => on_change.call(Some(next.to_lowercase().into())),
        }
    });
    let pick = with!((on_change) move |color: Str| on_change.call(Some(color.to_lowercase().into())));
    jsx! {
        <FocusRing within offset={-2.0}>
            <div className={cx![styles::field, FormSurface::surface]} data-flx="theme-settings.token-row.color-control.field">
                <input type="text" className={cx![styles::input, styles::colorInput]} value={draft.get()} placeholder={placeholder}
                    spellCheck={false} onChange={move |event: InputEvent| draft.set(event.value().into())} onBlur={commit} onKeyDown={leave_on_enter}
                    aria-label={tr!("Hex value for {tokenLabel}", tokenLabel = &label)}
                    data-flx="theme-settings.token-row.color-control.input.set-draft.text" />
                <div className={styles::divider} data-flx="theme-settings.token-row.color-control.divider" />
                <ColorSwatch cssColor={css_color} hex={hex.unwrap_or("#000000".into())} onChange={pick} onReset={move || on_change.call(None)}
                    ariaLabel={tr!("Edit colour for {tokenLabel}", tokenLabel = &label)}
                    dialogLabel={tr!("Colour picker for {tokenLabel}", tokenLabel = &label)}
                    className={styles::swatch} popoverClassName={styles::popover} dataFlx="theme-settings.token-row.color-control" />
            </div>
        </FocusRing>
    }
}

#[component]
fn TextControl(kind: &'static str, label: Str, current_value: Str, default_value: Str, on_change: Callback<Option<Str>>) -> Node {
    let draft = use_draft(current_value.clone());
    let commit = with!((current_value) move || {
        let typed = draft.get();
        let typed = typed.trim();
        if *typed != *current_value {
            on_change.call((!typed.is_empty()).then(|| typed.to_owned().into()));
        }
    });
    let font = [current_value, default_value.clone(), "inherit".into()].into_iter().find(|font| !font.is_empty());
    jsx! {
        <FocusRing within offset={-2.0}>
            <div className={cx![styles::field, styles::textField, FormSurface::surface]} data-flx="theme-settings.token-row.text-control.field">
                {(kind == "font").then(|| jsx! {
                    <span className={styles::fontPreview} style={style! { "font-family" => font.unwrap_or_default() }} aria-hidden="true"
                        data-flx="theme-settings.token-row.text-control.font-preview">"Aa"</span>
                })}
                <input type="text" className={styles::input} value={draft.get()} placeholder={default_value} spellCheck={false}
                    onChange={move |event: InputEvent| draft.set(event.value().into())} onBlur={commit} onKeyDown={leave_on_enter}
                    aria-label={tr!("Value for {tokenLabel}", tokenLabel = label)}
                    data-flx="theme-settings.token-row.text-control.input.set-draft.text" />
            </div>
        </FocusRing>
    }
}

/// One variable of the theme. An empty `current_value` is the theme's own; `on_change(None)` goes back to that.
#[component]
pub fn TokenRow(name: &'static str, kind: &'static str, current_value: Str, default_value: &'static str, on_change: Callback<Option<Str>>) -> Node {
    let label: Str = humanize_variable_name(name).into();
    let overridden = !current_value.is_empty();
    let reset = with!((on_change) move || on_change.call(None));
    jsx! {
        <div className={styles::row} data-flx="theme-settings.token-row.row">
            <div className={styles::text} data-flx="theme-settings.token-row.text">
                <span className={styles::label} data-flx="theme-settings.token-row.label">{&label}</span>
                <span className={styles::variableName} data-flx="theme-settings.token-row.variable-name">{name}</span>
            </div>
            <div className={styles::controls} data-flx="theme-settings.token-row.controls">
                {if kind == "color" {
                    jsx! { <ColorControl label={&label} currentValue={current_value} defaultValue={default_value} onChange={on_change} /> }
                } else {
                    jsx! { <TextControl kind={kind} label={&label} currentValue={current_value} defaultValue={default_value} onChange={on_change} /> }
                }}
                {if overridden {
                    jsx! {
                        <FocusRing offset={-2.0}>
                            <button type="button" className={styles::resetButton} aria-label={tr!("Reset {tokenLabel} to default", tokenLabel = label)}
                                onClick={reset} data-flx="theme-settings.token-row.reset-button.change">
                                <ArrowCounterClockwiseIcon size={rem_from_px(16.0)} weight={Weight::Bold}
                                    data-flx="theme-settings.token-row.arrow-counter-clockwise-icon" />
                            </button>
                        </FocusRing>
                    }
                } else {
                    jsx! { <span className={styles::resetSpacer} data-flx="theme-settings.token-row.reset-spacer" /> }
                }}
            </div>
        </div>
    }
}
