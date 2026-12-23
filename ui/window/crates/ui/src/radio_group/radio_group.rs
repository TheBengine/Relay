// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/radio_group/RadioGroup.tsx, on @radix-ui/react-radio-group and react-roving-focus

use crate::utils::bubble_input::{state_name, use_bubble, use_form_reset, BubbleInput};
use crate::FocusRing;
use css::RadioGroup as styles;
use view::prelude::*;
use view::web::HtmlButtonElement;

/// `value` as text, as the source writes other kinds too (`"true"`, `"null"`, `"5"`).
#[derive(Clone, PartialEq, Default)]
pub struct RadioOption {
    pub value: Str,
    pub name: Node,
    pub desc: Node,
    pub disabled: bool,
}
impl RadioOption {
    pub fn new(value: impl Into<Str>, name: impl IntoNode) -> Self {
        Self { value: value.into(), name: name.into_node(), ..Self::default() }
    }
    pub fn desc(mut self, desc: impl IntoNode) -> Self {
        self.desc = desc.into_node();
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OptionAlign {
    #[default]
    Start,
    Center,
}

/// What the options know of their group.
#[derive(Clone, Copy, PartialEq)]
struct Roving {
    group: State<Option<HtmlElement>>,
    /// The option that Tab leads to, by its value.
    tab_stop: State<Option<Str>>,
    is_tabbing_back_out: State<bool>,
    is_arrow_key_pressed: Ref<bool>,
}

impl Roving {
    /// The options that can be chosen, in the order of the page.
    fn items(self) -> Vec<HtmlButtonElement> {
        let Some(group) = rx::untracked(|| self.group.get()) else { return Vec::new() };
        let Ok(found) = group.query_selector_all("button[role=radio]") else { return Vec::new() };
        let items = (0..found.length()).filter_map(|at| found.get(at)?.dyn_into::<HtmlButtonElement>().ok());
        items.filter(|item| !item.disabled()).collect()
    }
}

fn focus_first(candidates: &[HtmlButtonElement]) {
    let before = dom::document().active_element();
    for candidate in candidates {
        if before.as_ref() == Some(candidate.as_ref()) {
            return;
        }
        let _ = candidate.focus();
        if dom::document().active_element() != before {
            return;
        }
    }
}

#[component]
fn RadioOptionItem(
    option: RadioOption,
    render_content: Option<Callback<(RadioOption, bool), Node>>,
    /// What the group was given; `is_checked` is what it shows.
    is_selected: bool,
    is_checked: bool,
    group_disabled: bool,
    align: OptionAlign,
    on_check: Callback<Str>,
    roving: Roving,
) -> Node {
    let radio = use_ref(|| None::<HtmlElement>);
    let (label_id, description_id) = (use_id(), use_id());
    let bubble = use_bubble();
    let set_control = use_callback((), move |element: Option<web::Element>| {
        bubble.control.set(element.map(JsCast::unchecked_into));
    });
    let value = option.value.clone();
    let is_disabled = option.disabled || group_disabled;
    let is_described = render_content.is_none() && !option.desc.is_empty();
    let is_tab_stop = roving.tab_stop.with(|stop| stop.as_ref() == Some(&value));
    let click = with!((value) move |e: MouseEvent| {
        if !is_checked {
            bubble.clicked(&e, true);
            on_check.call(value.clone());
        }
        bubble.stop(&e);
    });
    let become_tab_stop = with!((value) move || roving.tab_stop.set(Some(value.clone())));
    let focus = with!((become_tab_stop) move || {
        if roving.is_arrow_key_pressed.get() {
            if let Some(radio) = radio.get() {
                radio.click();
            }
        }
        become_tab_stop();
    });
    let key_down = move |e: KeyboardEvent| {
        let key = e.key();
        if key == "Enter" {
            e.prevent_default();
        }
        if key == "Tab" && e.shift_key() {
            roving.is_tabbing_back_out.set(true);
            return;
        }
        let current: HtmlButtonElement = e.current();
        if e.target_element().as_ref() != Some(current.as_ref()) {
            return;
        }
        if !matches!(key.as_str(), "ArrowUp" | "ArrowDown" | "PageUp" | "Home" | "PageDown" | "End") {
            return;
        }
        if e.meta_key() || e.ctrl_key() || e.alt_key() || e.shift_key() {
            return;
        }
        e.prevent_default();
        let mut items = roving.items();
        if matches!(key.as_str(), "PageDown" | "End" | "ArrowUp") {
            items.reverse();
        }
        if matches!(key.as_str(), "ArrowUp" | "ArrowDown") {
            let next = items.iter().position(|item| *item == current).map_or(0, |at| at + 1);
            items.rotate_left(next);
        }
        view::set_timeout(0, move || focus_first(&items));
    };
    jsx! { <>
        <FocusRing
            focusTarget={radio}
            ringTarget={radio}
            offset={-2.0}
            ringClassName={styles::focusRing}
            enabled={!is_disabled}
            data-flx="ui.radio-group.radio-group.radio-option-item.focus-ring"
        >
            <button
                type="button"
                role="radio"
                aria-checked={is_checked}
                data-state={state_name(is_checked)}
                data-disabled={is_disabled.then_some("")}
                disabled={is_disabled}
                value={value.clone()}
                tabIndex={if is_tab_stop { 0 } else { -1 }}
                data-orientation="vertical"
                data-radix-collection-item=""
                ref={radio}
                {..Attrs::new().refer(set_control)}
                onMouseDown={become_tab_stop}
                onFocus={focus}
                onKeyDown={key_down}
                onClick={click}
                aria-labelledby={is_described.then(|| label_id.clone())}
                aria-describedby={is_described.then(|| description_id.clone())}
                className={cx![styles::radioGroupOption, (align == OptionAlign::Center, styles::radioGroupOptionCenter)]}
                data-flx="ui.radio-group.radio-group.radio-option-item.radio-group-option"
            >
                <svg
                    className={styles::radioIndicator} width="20" height="20" viewBox="0 0 40 40" fill="none"
                    shapeRendering="geometricPrecision" aria-hidden="true"
                    data-flx="ui.radio-group.radio-group.radio-option-item.radio-indicator"
                >
                    <circle cx="20" cy="20" r="20" className={styles::outerRadioBase} data-flx="ui.radio-group.radio-group.radio-option-item.outer-radio-base" />
                    <circle cx="20" cy="20" r="20" className={styles::outerRadioFill} data-flx="ui.radio-group.radio-group.radio-option-item.outer-radio-fill" />
                    <circle cx="20" cy="20" r="8" className={styles::innerDotRadio} data-flx="ui.radio-group.radio-group.radio-option-item.inner-dot-radio" />
                </svg>
                <div className={styles::stack} data-flx="ui.radio-group.radio-group.radio-option-item.stack">
                    {match &render_content {
                        Some(render) => jsx! {
                            <div className={styles::customContent} data-flx="ui.radio-group.radio-group.radio-option-item.custom-content">
                                {render.call((option.clone(), is_selected))}
                            </div>
                        },
                        None => jsx! { <>
                            <span id={label_id} className={styles::label} data-flx="ui.radio-group.radio-group.radio-option-item.label">
                                <div className={styles::labelText} data-flx="ui.radio-group.radio-group.radio-option-item.label-text">{&option.name}</div>
                            </span>
                            {is_described.then(|| jsx! {
                                <div id={description_id} className={styles::description} data-flx="ui.radio-group.radio-group.radio-option-item.description">
                                    {&option.desc}
                                </div>
                            })}
                        </> },
                    }}
                </div>
            </button>
        </FocusRing>
        {bubble.is_form_control().then(|| jsx! {
            <BubbleInput kind={"radio"} bubble={bubble} checked={is_checked} disabled={is_disabled} value={value} />
        })}
    </> }
}

/// `aria-label` is the only other attribute that is used, as in the source.
#[component]
pub fn RadioGroup(
    options: Vec<RadioOption>,
    value: Option<Str>,
    disabled: bool,
    class_name: Option<Str>,
    on_change: Callback<Str>,
    render_content: Option<Callback<(RadioOption, bool), Node>>,
    #[default(OptionAlign::Start)] option_align: OptionAlign,
    #[rest] rest: Attrs,
) -> Node {
    let roving = Roving {
        group: use_state(|| None),
        tab_stop: use_state(|| None),
        is_tabbing_back_out: use_state(|| false),
        is_arrow_key_pressed: use_ref(|| false),
    };
    use_effect((), move || {
        let document = dom::document();
        let pressed = roving.is_arrow_key_pressed;
        let down = Listener::new(&document, "keydown", move |e: web::KeyboardEvent| {
            if e.key().starts_with("Arrow") {
                pressed.set(true);
            }
        });
        (down, Listener::new(&document, "keyup", move |_: web::KeyboardEvent| pressed.set(false)))
    });
    // As long as it is given no value it keeps the one that was picked, and tells of it a little later.
    let own = use_state(|| None::<Str>);
    let told = use_ref(|| None::<Str>);
    use_effect(own.get(), with!((on_change) move || {
        let picked = own.get();
        if told.replace(picked.clone()) != picked {
            if let Some(picked) = picked {
                on_change.call(picked)
            }
        }
    }));
    let pick = with!((value) move |next: Option<Str>| match (&value, next) {
        (None, next) => own.set(next),
        (Some(value), Some(next)) if *value != next => on_change.call(next),
        _ => {}
    });
    let first = use_ref(|| value.clone());
    use_form_reset(roving.group, with!((pick) move || pick(first.get())));
    let shown = value.clone().or_else(|| own.get());
    let set_group = use_callback((), move |element: Option<web::Element>| {
        roving.group.set(element.map(JsCast::unchecked_into));
    });
    let is_click_focus = use_ref(|| false);
    let can_focus = !disabled && options.iter().any(|option| !option.disabled);
    let focus = move |e: FocusEvent| {
        let is_own = e.target_element() == Some(e.current_target());
        if is_own && !is_click_focus.get() && !roving.is_tabbing_back_out.get() {
            let items = roving.items();
            let stop = roving.tab_stop.get();
            let active = items.iter().find(|item| item.get_attribute("aria-checked").as_deref() == Some("true"));
            let current = items.iter().find(|item| stop.as_ref().is_some_and(|stop| *stop == item.value()));
            focus_first(&active.into_iter().chain(current).chain(&items).cloned().collect::<Vec<_>>());
        }
        is_click_focus.set(false);
    };
    jsx! {
        <div
            role="radiogroup"
            aria-required={false}
            aria-orientation="vertical"
            aria-disabled={disabled.then_some(true)}
            data-disabled={disabled.then_some("")}
            dir="ltr"
            tabIndex={if roving.is_tabbing_back_out.get() || !can_focus { -1 } else { 0 }}
            data-orientation="vertical"
            style={style! { "outline" => "none" }}
            ref={set_group}
            onMouseDown={move || is_click_focus.set(true)}
            onFocus={focus}
            onBlur={move || roving.is_tabbing_back_out.set(false)}
            className={cx![styles::group, class_name]}
            aria-label={rest.text("aria-label")}
            data-flx="ui.radio-group.radio-group.group"
        >
            {options.iter().map(|option| jsx! {
                <RadioOptionItem
                    key={option.value.clone()}
                    option={option}
                    renderContent={render_content.clone()}
                    isSelected={value.as_ref() == Some(&option.value)}
                    isChecked={shown.as_ref() == Some(&option.value)}
                    groupDisabled={disabled}
                    align={option_align}
                    onCheck={with!((pick) move |value: Str| pick(Some(value)))}
                    roving={roving}
                />
            }).collect::<Vec<_>>()}
        </div>
    }
}
