// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/radio_group/RadioGroup.tsx and @radix-ui/react-radio-group

use css::RadioGroup as styles;
use crate::utils::bubble_input::{use_bubble, BubbleInput};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

const ITEM: &str = "[data-radix-collection-item]";

/// `value` tells the options apart; what is no text is written as one.
#[derive(Clone, PartialEq, Default)]
pub struct RadioOption {
    pub value: Str,
    pub name: Node,
    pub desc: Node,
    pub disabled: bool,
}
impl RadioOption {
    pub fn new(value: impl Into<Str>, name: impl view::IntoNode) -> Self {
        Self { value: value.into(), name: name.into_node(), ..Self::default() }
    }
    pub fn desc(mut self, desc: impl view::IntoNode) -> Self {
        self.desc = desc.into_node();
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

fn enabled_items(group: Option<HtmlElement>) -> Vec<HtmlElement> {
    let Some(found) = group.and_then(|group| group.query_selector_all(ITEM).ok()) else { return Vec::new() };
    let items = (0..found.length()).filter_map(|at| found.item(at)).map(|item| item.unchecked_into::<HtmlElement>());
    items.filter(|item| !item.has_attribute("disabled")).collect()
}

/// The item Tab stops at; the arrows go on from there and choose.
#[component]
fn RadioOptionItem(
    option: RadioOption,
    render_content: Option<Callback<(RadioOption, bool), Node>>,
    is_selected: bool,
    disabled: bool,
    centered: bool,
    is_tab_stop: bool,
    on_focus: Callback,
    on_choose: Callback,
) -> Node {
    let radio = use_ref(|| None::<HtmlElement>);
    let bubble = use_bubble();
    use_layout_effect((), move || bubble.control.set(radio.get()));
    let own_value = option.value.clone();
    let label_id = use_id();
    let description_id = use_id();
    let described = render_content.is_none() && !option.desc.is_empty();
    let state = if is_selected { "checked" } else { "unchecked" };
    jsx! {
        <>
        <FocusRing focusTarget={radio} ringTarget={radio} offset={-2} ringClassName={styles::focusRing} enabled={!disabled}
            data-flx="ui.radio-group.radio-group.radio-option-item.focus-ring">
            <button
                ref={radio}
                type="button"
                role="radio"
                aria-checked={is_selected}
                data-state={state}
                data-disabled={disabled.then_some("")}
                disabled={disabled}
                value={option.value.clone()}
                tabIndex={if is_tab_stop { 0 } else { -1 }}
                data-orientation="vertical"
                data-radix-collection-item=""
                aria-labelledby={described.then(|| label_id.clone())}
                aria-describedby={described.then(|| description_id.clone())}
                className={cx![styles::radioGroupOption, (centered, styles::radioGroupOptionCenter)]}
                onFocus={move || on_focus.run()}
                onClick={move |event: MouseEvent| {
                    bubble.clicked(&event, true);
                    on_choose.run();
                    bubble.stop(&event);
                }}
                onKeyDown={|event: KeyboardEvent| if event.key() == "Enter" { event.prevent_default() }}
                data-flx="ui.radio-group.radio-group.radio-option-item.radio-group-option"
            >
                <svg className={styles::radioIndicator} width="20" height="20" viewBox="0 0 40 40" fill="none"
                    shapeRendering="geometricPrecision" aria-hidden="true"
                    data-flx="ui.radio-group.radio-group.radio-option-item.radio-indicator">
                    <circle cx="20" cy="20" r="20" className={styles::outerRadioBase}
                        data-flx="ui.radio-group.radio-group.radio-option-item.outer-radio-base" />
                    <circle cx="20" cy="20" r="20" className={styles::outerRadioFill}
                        data-flx="ui.radio-group.radio-group.radio-option-item.outer-radio-fill" />
                    <circle cx="20" cy="20" r="8" className={styles::innerDotRadio}
                        data-flx="ui.radio-group.radio-group.radio-option-item.inner-dot-radio" />
                </svg>
                <div className={styles::stack} data-flx="ui.radio-group.radio-group.radio-option-item.stack">
                    {match render_content {
                        Some(render) => jsx! {
                            <div className={styles::customContent} data-flx="ui.radio-group.radio-group.radio-option-item.custom-content">
                                {render.call((option, is_selected))}
                            </div>
                        },
                        None => jsx! {
                            <>
                                <span id={label_id} className={styles::label} data-flx="ui.radio-group.radio-group.radio-option-item.label">
                                    <div className={styles::labelText} data-flx="ui.radio-group.radio-group.radio-option-item.label-text">
                                        {option.name}
                                    </div>
                                </span>
                                {described.then(|| jsx! {
                                    <div id={description_id} className={styles::description}
                                        data-flx="ui.radio-group.radio-group.radio-option-item.description">
                                        {option.desc}
                                    </div>
                                })}
                            </>
                        },
                    }}
                </div>
            </button>
        </FocusRing>
        {bubble.is_form_control().then(|| jsx! {
            <BubbleInput kind="radio" bubble={bubble} checked={is_selected} disabled={disabled} value={own_value} />
        })}
        </>
    }
}

#[component]
pub fn RadioGroup(
    options: Vec<RadioOption>,
    /// Compared with the options' `value`; `None`: nothing is chosen.
    value: Option<Str>,
    disabled: bool,
    class_name: Option<Str>,
    on_change: Callback<Str>,
    render_content: Option<Callback<(RadioOption, bool), Node>>,
    centered: bool,
    aria_label: Option<Str>,
) -> Node {
    let group = use_ref(|| None::<HtmlElement>);
    let tab_stop = use_state(|| None::<Str>);
    let is_tabbing_back = use_state(|| false);
    let is_pointer = use_ref(|| false);
    let on_key_down = move |event: KeyboardEvent| {
        let step = match event.key().as_str() {
            "ArrowDown" | "ArrowRight" => 1,
            "ArrowUp" | "ArrowLeft" => -1,
            "Tab" => {
                is_tabbing_back.set(event.shift_key());
                return;
            }
            _ => return,
        };
        if event.ctrl_key() || event.alt_key() || event.meta_key() || event.shift_key() {
            return;
        }
        let items = enabled_items(group.get());
        let target = event.target_element();
        let Some(at) = items.iter().position(|item| Some(item.unchecked_ref::<web::Element>()) == target.as_ref()) else { return };
        event.prevent_default();
        let next = (at as i32 + step).rem_euclid(items.len() as i32) as usize;
        if let Some(next) = items.get(next) {
            let _ = next.focus();
            next.click();
        }
    };
    let on_focus = move |event: view::FocusEvent| {
        if event.target_element().as_ref() != Some(&event.current_target()) || is_pointer.get() || is_tabbing_back.get() {
            return;
        }
        let items = enabled_items(group.get());
        let is_checked = |item: &&HtmlElement| item.get_attribute("data-state").as_deref() == Some("checked");
        if let Some(first) = items.iter().find(is_checked).or(items.first()) {
            let _ = first.focus();
        }
    };
    jsx! {
        <div
            ref={group}
            role="radiogroup"
            aria-required="false"
            aria-orientation="vertical"
            data-orientation="vertical"
            data-disabled={disabled.then_some("")}
            dir="ltr"
            tabIndex={if is_tabbing_back.get() || options.iter().all(|option| option.disabled || disabled) { -1 } else { 0 }}
            style={style! { "outline" => "none" }}
            className={cx![styles::group, class_name]}
            aria-label={aria_label}
            onKeyDown={on_key_down}
            onMouseDown={move || is_pointer.set(true)}
            onFocus={on_focus}
            onBlur={move || is_tabbing_back.set(false)}
            onClick={move || is_pointer.set(false)}
            data-flx="ui.radio-group.radio-group.group"
        >
            {options.into_iter().map(|option| {
                let own = option.value.clone();
                let is_selected = value.as_ref() == Some(&own);
                jsx! {
                    <RadioOptionItem
                        key={own.clone()}
                        disabled={option.disabled || disabled}
                        option={option}
                        renderContent={render_content.clone()}
                        isSelected={is_selected}
                        centered={centered}
                        isTabStop={tab_stop.get().as_ref() == Some(&own)}
                        onFocus={with!((own) move || tab_stop.set(Some(own.clone())))}
                        onChoose={with!((on_change, own) move || if !is_selected { on_change.call(own.clone()) })}
                    />
                }
            }).collect::<Vec<_>>()}
        </div>
    }
}
