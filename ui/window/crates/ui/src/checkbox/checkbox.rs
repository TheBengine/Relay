// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/checkbox/Checkbox.tsx

use crate::theme::rem_from_px;
use crate::utils::bubble_input::{state_name, ToggleButton};
use crate::FocusRing;
use css::Checkbox as styles;
use icons::CheckIcon;
use view::prelude::*;
use view::Attr;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CheckboxType {
    #[default]
    Box,
    Round,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CheckboxVariant {
    #[default]
    Default,
    Menu,
}
/// In pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CheckboxSize(pub f64);
impl CheckboxSize {
    pub const SMALL: Self = Self(18.0);
}

/// Of other attributes only `aria-label`, `aria-describedby`, `aria-hidden`, `aria-invalid`,
/// `aria-required`, `onFocus` and `onBlur` are used, as in the source.
#[component]
pub fn Checkbox(
    checked: bool,
    disabled: bool,
    read_only: bool,
    #[default(CheckboxType::Box)] r#type: CheckboxType,
    class_name: Option<Str>,
    children: Node,
    no_focus: bool,
    #[default(CheckboxSize(24.0))] size: CheckboxSize,
    #[default(CheckboxVariant::Default)] variant: CheckboxVariant,
    on_change: Option<Callback<bool>>,
    #[rest] mut rest: Attrs,
) -> Node {
    let root = use_ref(|| None::<HtmlElement>);
    let label = use_ref(|| None::<HtmlElement>);
    let base_id = use_id();
    let checkbox_id = format!("{base_id}-checkbox-input");
    let size_rem = rem_from_px(size.0);
    let is_active = !disabled && !read_only;
    let is_menu = variant == CheckboxVariant::Menu;
    let is_hidden = rest.text("aria-hidden").as_deref() == Some("true");
    let wrapper_class = cx![
        styles::checkboxWrapper,
        disabled.then_some(if is_menu { styles::menuDisabled } else { styles::disabled }),
        class_name,
    ];
    let wrapper_style = style! { "min-height" => size_rem.clone(), "--checkbox-size" => size_rem.clone() };
    let box_class = cx![
        styles::checkbox,
        if r#type == CheckboxType::Round { styles::round } else { styles::r#box },
        (checked, styles::checked),
        (is_menu && checked, styles::menuChecked),
    ];
    let box_style = style! { "width" => size_rem.clone(), "height" => size_rem };
    let check = |data_flx: &'static str| {
        let size = rem_from_px((size.0 * 0.75).floor());
        checked.then(|| jsx! { <CheckIcon size={size} weight="bold" className={styles::checkIcon} data-flx={data_flx} /> })
    };
    if is_hidden {
        return jsx! {
            <span className={wrapper_class} style={wrapper_style} aria-hidden={true} data-flx="ui.checkbox.checkbox.checkbox-wrapper">
                <span className={box_class} style={box_style} data-flx="ui.checkbox.checkbox.checkbox">
                    <span className={styles::checkboxIndicator} data-flx="ui.checkbox.checkbox.checkbox-indicator">
                        {check("ui.checkbox.checkbox.check-icon")}
                    </span>
                </span>
            </span>
        };
    }
    let on_focus = rest.take_handler("focusin");
    let on_blur = rest.take_handler("focusout");
    let given = |name: &str| rest.get(name).cloned().unwrap_or(Attr::None);
    let has_label = !children.is_empty();
    jsx! {
        <FocusRing focusTarget={root} ringTarget={label} offset={4.0} enabled={!no_focus} data-flx="ui.checkbox.checkbox.focus-ring">
            <label ref={label} className={wrapper_class} htmlFor={checkbox_id.clone()} style={wrapper_style} data-flx="ui.checkbox.checkbox.checkbox-wrapper--2">
                <ToggleButton
                    role={"checkbox"}
                    ref={root}
                    checked={checked}
                    disabled={disabled}
                    onCheckedChange={move |next: bool| {
                        if let Some(on_change) = on_change.as_ref().filter(|_| is_active) {
                            on_change.call(next)
                        }
                    }}
                    onFocus={move |e: FocusEvent| {
                        if let Some(on_focus) = on_focus.as_ref().filter(|_| is_active && !no_focus) {
                            on_focus.call(e.fired())
                        }
                    }}
                    onBlur={on_blur}
                    className={box_class}
                    style={box_style}
                    aria-label={given("aria-label")}
                    aria-describedby={given("aria-describedby")}
                    aria-invalid={given("aria-invalid")}
                    aria-required={given("aria-required")}
                    tabIndex={0}
                    id={checkbox_id}
                    data-flx="ui.checkbox.checkbox.checkbox.shortcut-key-down"
                >
                    {checked.then(|| jsx! {
                        <span
                            data-state={state_name(checked)}
                            data-disabled={disabled.then_some("")}
                            className={styles::checkboxIndicator}
                            style={style! { "pointer-events" => "none" }}
                            data-flx="ui.checkbox.checkbox.checkbox-indicator--2"
                        >
                            {check("ui.checkbox.checkbox.check-icon--2")}
                        </span>
                    })}
                </ToggleButton>
                {has_label.then(|| jsx! {
                    <div className={cx![styles::label, (is_active, styles::labelInteractive)]} data-flx="ui.checkbox.checkbox.label">
                        <div className={styles::labelText} data-flx="ui.checkbox.checkbox.label-text">{children}</div>
                    </div>
                })}
            </label>
        </FocusRing>
    }
}
