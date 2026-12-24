// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/form/FormCombobox.tsx

use super::input::{group_attributes, visually_hidden, ComboboxClear, ComboboxInput, ComboboxTrigger};
use super::popup::{ComboboxItem, ComboboxList, ComboboxPortal, ComboboxPositioner, ItemState};
use super::root::{use_combobox_root, Reason, RootOptions};
use crate::state::layer_manager::{layer_manager, LayerType};
use crate::utils::password_manager_autocomplete::password_manager_ignore_attributes;
use base::tr;
use css::FormCombobox as styles;
use icons::{CaretDownIcon, CheckIcon, CircleNotchIcon, XIcon};
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use ui_base::overlay::use_portal_host;
use ui_base::scroller::Scroller;
use ui_base::utils::js::trim;
use view::prelude::*;
use view::web::HtmlInputElement;

/// Numbers are given as text; `None` is the source's `null`. What else a choice needs to be drawn is found by its value.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ComboboxOption {
    pub value: Option<Str>,
    pub label: Str,
    pub is_disabled: bool,
}
impl ComboboxOption {
    pub fn new(value: impl Into<Str>, label: impl Into<Str>) -> Self {
        Self { value: Some(value.into()), label: label.into(), is_disabled: false }
    }
    /// The choice of nothing.
    pub fn none(label: impl Into<Str>) -> Self {
        Self { value: None, label: label.into(), is_disabled: false }
    }
    pub fn disabled(self, is_disabled: bool) -> Self {
        Self { is_disabled, ..self }
    }
    pub(super) fn value_text(&self) -> &str {
        self.value.as_deref().unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ComboboxDensity {
    #[default]
    Default,
    Compact,
    CompactOverlay,
}
impl ComboboxDensity {
    fn pick(self, of: [&'static str; 3]) -> &'static str {
        let [default, compact, overlay] = of;
        match self {
            Self::Default => default,
            Self::Compact => compact,
            Self::CompactOverlay => overlay,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ComboboxMenuPlacement {
    #[default]
    Auto,
    Bottom,
    Top,
}

/// How high a long list (15 or more) gets.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum MaxMenuHeight {
    #[default]
    Usual,
    Px(f64),
    /// As high as there is room; the source's `null`.
    Any,
}

const COMBOBOX_DEFAULT_MAX_HEIGHT: f64 = 300.0;
const COMBOBOX_SCROLL_ITEM_THRESHOLD: usize = 15;

fn normalize_numeric(value: &str) -> Option<&str> {
    let digits = trim(value);
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    // At least one digit stays.
    is_number.then(|| match digits.trim_start_matches('0') {
        "" => "0",
        rest => rest,
    })
}

fn is_match(option: &ComboboxOption, input: &str, filter: Option<&Callback<(ComboboxOption, Str), bool>>) -> bool {
    match filter {
        Some(filter) => filter.call((option.clone(), input.to_owned().into())),
        None => option.label.to_lowercase().contains(&input.to_lowercase()),
    }
}

#[component]
pub fn Combobox(
    label: Node,
    description: Option<Str>,
    value: Option<Str>,
    options: Vec<ComboboxOption>,
    on_change: Callback<Option<Str>>,
    disabled: bool,
    error: Option<Str>,
    placeholder: Option<Str>,
    id: Option<Str>,
    class_name: Option<Str>,
    #[default(true)] is_searchable: bool,
    on_input_value_change: Option<Callback<Str>>,
    tab_index: Option<i32>,
    #[default(true)] blur_input_on_select: bool,
    open_menu_on_focus: bool,
    #[default(true)] close_menu_on_select: bool,
    auto_select_exact_match: bool,
    /// What was typed and all options; answers the value meant, if any.
    auto_select_value_from_input: Option<Callback<(Str, Vec<ComboboxOption>), Option<Str>>>,
    is_loading: bool,
    is_clearable: bool,
    /// An option and what was typed.
    filter_option: Option<Callback<(ComboboxOption, Str), bool>>,
    #[default(ComboboxMenuPlacement::Auto)] menu_placement: ComboboxMenuPlacement,
    #[default(MaxMenuHeight::Usual)] max_menu_height: MaxMenuHeight,
    menu_min_width: Option<f64>,
    wrap_menu_text: bool,
    /// An option and whether it is chosen. `Node::Empty` shows its label.
    render_option: Option<Callback<(ComboboxOption, bool), Node>>,
    render_value: Option<Callback<ComboboxOption, Node>>,
    #[default(ComboboxDensity::Default)] density: ComboboxDensity,
    dir: Option<Str>,
    /// `aria-label` and `data-flx`.
    #[rest] rest: Attrs,
) -> Node {
    let resolves_input = auto_select_value_from_input.is_some();
    let portal_host = use_portal_host();
    let generated_id = use_id();
    let input_id = id.unwrap_or(generated_id);
    let input_ref = use_ref(|| None::<HtmlInputElement>);
    let control_ref = use_ref(|| None::<HtmlElement>);
    let open_state = use_state(|| false);
    let is_typing = use_state(|| false);
    let open = open_state.get();
    use_effect((open, input_id.clone()), with!((input_id) move || {
        open.then(|| {
            let key = Str::from(format!("form-combobox-{input_id}"));
            let close = Callback::new(move |()| {
                is_typing.set(false);
                open_state.set(false);
            });
            let document = input_ref.get().and_then(|input| input.owner_document()).unwrap_or_else(dom::document);
            layer_manager().add_layer(LayerType::Popout, key.clone(), Some(close), Some(document));
            move || layer_manager().remove_layer(LayerType::Popout, &key)
        })
    }));
    // The same list object as long as the same is in it.
    let kept_options = use_ref(|| Rc::new(Vec::new()));
    if kept_options.with(|kept| **kept != options) {
        kept_options.set(Rc::new(options));
    }
    let options: Rc<Vec<ComboboxOption>> = kept_options.get();
    let selected = options.iter().position(|option| option.value == value);
    let selected_option = selected.and_then(|selected| options.get(selected)).cloned();

    let resolve_input_value = with!((options, filter_option) move |input: &str| -> Option<Option<Str>> {
        let lowered = trim(input).to_lowercase();
        let by_label = options.iter().find(|option| trim(&option.label).to_lowercase() == lowered);
        if let Some(option) = by_label {
            return Some(option.value.clone());
        }
        let custom = auto_select_value_from_input.as_ref().and_then(|resolve| resolve.call((input.to_owned().into(), options.to_vec())));
        if custom.is_some() {
            return Some(custom);
        }
        if !auto_select_exact_match {
            return None;
        }
        let numeric = normalize_numeric(input);
        let mut candidates = options.iter().filter(|option| {
            let value = option.value_text();
            value == input
                || option.label.to_lowercase() == input.to_lowercase()
                || numeric.is_some() && normalize_numeric(value) == numeric
        });
        if let (Some(only), None) = (candidates.next(), candidates.next()) {
            return Some(only.value.clone());
        }
        options.iter().find(|option| is_match(option, input, filter_option.as_ref())).map(|option| option.value.clone())
    });
    let resolves = auto_select_exact_match || resolves_input;
    let handle_blur = with!((on_change) move |event: FocusEvent| {
        let typed = event.value();
        let typed = trim(&typed);
        if resolves && !typed.is_empty() {
            if let Some(value) = resolve_input_value(typed) {
                on_change.call(value);
            }
        }
    });
    let select_selected_label = move || {
        if let Some(input) = input_ref.get().filter(|_| is_searchable && !untracked(|| is_typing.get())) {
            input.select();
        }
    };
    let handle_focus = move || {
        if open_menu_on_focus && !disabled {
            open_state.set(true);
        }
        select_selected_label();
    };
    let handle_input_pointer_down = move |event: PointerEvent| {
        if is_searchable || disabled {
            return;
        }
        event.prevent_default();
        if let Some(input) = input_ref.get() {
            let _ = input.focus();
        }
        open_state.set(!open);
    };
    let root = use_combobox_root(RootOptions {
        id: input_id.clone(),
        options: options.clone(),
        selected,
        open,
        disabled,
        filter: Some(use_latest(move |(option, query): (ComboboxOption, Str)| is_match(&option, &query, filter_option.as_ref())))
            .filter(|_| is_searchable),
        open_on_input_click: is_searchable,
        is_input_inside: false,
        on_input_value_change: Callback::new(move |(text, reason): (Str, Reason)| {
            if matches!(reason, Reason::InputChange { .. }) {
                is_typing.set(true);
            }
            if let Some(told) = &on_input_value_change {
                told.call(text);
            }
        }),
        on_open_change: Callback::new(move |(next, reason): (bool, Reason)| {
            if !next && !close_menu_on_select && reason == Reason::ItemPress {
                return false;
            }
            if !next {
                is_typing.set(false);
            }
            open_state.set(next);
            true
        }),
        on_value_change: Callback::new(with!((options, on_change) move |(next, reason): (Option<usize>, Reason)| {
            match next.and_then(|next| options.get(next)) {
                Some(option) => on_change.call(option.value.clone()),
                None if is_clearable => on_change.call(None),
                None => {}
            }
            if blur_input_on_select && reason == Reason::ItemPress {
                view::next_frame(move || {
                    if let Some(input) = input_ref.get() {
                        let _ = input.blur();
                    }
                });
            }
        })),
    });

    let popup_max_height = match max_menu_height {
        _ if options.len() < COMBOBOX_SCROLL_ITEM_THRESHOLD => "var(--available-height)".to_owned(),
        MaxMenuHeight::Any => "var(--available-height)".to_owned(),
        MaxMenuHeight::Usual => format!("min(var(--available-height), {COMBOBOX_DEFAULT_MAX_HEIGHT}px)"),
        MaxMenuHeight::Px(height) => format!("min(var(--available-height), {height}px)"),
    };
    let popup_min_width = menu_min_width
        .map_or("var(--anchor-width)".to_owned(), |width| format!("max(var(--anchor-width), {width}px)"));
    let popup_style = style! { "max-height" => popup_max_height, "min-width" => popup_min_width };
    let rendered_value = match (&render_value, &selected_option) {
        (Some(render), Some(option)) => render.call(option.clone()),
        _ => Node::Empty,
    };
    let should_show_value_overlay = !rendered_value.is_empty() && (!open || !is_searchable || !is_typing.get());
    let has_selected_value = selected_option.is_some();
    let empty_message = if is_loading { tr!("Loading…") } else { tr!("No results found") };
    let input_class = cx![
        styles::input,
        density.pick([styles::inputDefault, styles::inputCompact, styles::inputCompactOverlay]),
        (should_show_value_overlay, styles::inputWithValueOverlay),
    ];
    let group_class = cx![
        styles::inputGroup,
        density.pick([styles::inputGroupDefault, styles::inputGroupCompact, styles::inputGroupCompactOverlay]),
        (open, styles::inputGroupOpen),
        (disabled, styles::inputGroupDisabled),
        (error.as_ref().is_some_and(|error| !error.is_empty()), styles::inputGroupError),
    ];
    let has_render_option = render_option.is_some();
    let item_class = use_callback((has_render_option, wrap_menu_text), move |state: ItemState| cx![
        styles::item,
        (has_render_option, styles::itemRendered),
        (state.highlighted, styles::itemHighlighted),
        (state.selected, styles::itemSelected),
        (state.disabled, styles::itemDisabled),
        (wrap_menu_text, styles::itemWrap),
    ]);
    let items = root.filtered.iter().enumerate().filter_map(|(index, place)| {
        let option = options.get(*place)?;
        let is_selected = selected == Some(*place);
        let rendered = render_option.as_ref().map(|render| render.call((option.clone(), is_selected)));
        let rendered = rendered.filter(|rendered| !rendered.is_empty()).unwrap_or_else(|| (&option.label).into_node());
        Some(jsx! {
            <ComboboxItem key={format!("{}-{index}", option.value_text())} root={&root} index={index} place={*place}
                isDisabled={option.is_disabled} className={&item_class} data-flx="ui.form.combobox.item">
                <span aria-hidden="true" data-selected={is_selected.then_some("")}
                    className={cx![styles::itemIndicator, (!is_selected, styles::itemIndicatorHidden)]}
                    data-flx="ui.form.combobox.item-indicator"
                >
                    <CheckIcon weight="bold" data-flx="ui.form.combobox.item-check-icon" />
                </span>
                <span className={styles::itemText} data-flx="ui.form.combobox.item-text">{rendered}</span>
            </ComboboxItem>
        })
    });
    let items = if root.mounted { items.collect::<Vec<_>>() } else { Vec::new() };
    let popup_class = cx![styles::popup, density.pick([styles::popupDefault, styles::popupCompact, styles::popupCompactOverlay])];
    let form_auto_complete = if is_searchable { "list" } else { "none" };
    jsx! {
        <div className={styles::container} data-flx={rest.text("data-flx").unwrap_or("ui.form.combobox.container".into())}>
            {(!label.is_empty()).then(|| jsx! {
                <label htmlFor={&input_id} className={cx![styles::label, (disabled, styles::disabled)]} data-flx="ui.form.combobox.label">
                    {label}
                </label>
            })}
            <div className={class_name} data-flx="ui.form.combobox.control-wrap">
                <FocusRing focusTarget={input_ref} ringTarget={control_ref} offset={-2} enabled={!disabled} within
                    data-flx="ui.form.combobox.focus-ring">
                    <div {..group_attributes(&root)} ref={control_ref} className={group_class} data-flx="ui.form.combobox.input-group">
                        <ComboboxInput root={&root} className={input_class}
                            ref={input_ref} placeholder={placeholder.unwrap_or_else(|| tr!("Select…").into())}
                            readOnly={!is_searchable} tabIndex={tab_index}
                            onBlur={handle_blur} onFocus={handle_focus} onClick={select_selected_label}
                            onPointerDown={handle_input_pointer_down} aria-label={rest.text("aria-label")}
                            {..password_manager_ignore_attributes()} data-flx="ui.form.combobox.input" />
                        {should_show_value_overlay.then(|| jsx! {
                            <div className={cx![
                                    styles::valueOverlay,
                                    density.pick([styles::valueOverlayDefault, styles::valueOverlayCompact, styles::valueOverlayCompactOverlay]),
                                    (is_clearable && has_selected_value, styles::valueOverlayWithClear),
                                ]}
                                aria-hidden="true" data-flx="ui.form.combobox.value-overlay"
                            >
                                {rendered_value}
                            </div>
                        })}
                        <div className={styles::actionButtons} data-flx="ui.form.combobox.action-buttons">
                            {is_clearable.then(|| jsx! {
                                <ComboboxClear root={&root} className={styles::clearButton} aria-label={tr!("Clear selection")}
                                    data-flx="ui.form.combobox.clear-button">
                                    <XIcon weight="bold" data-flx="ui.form.combobox.clear-icon" />
                                </ComboboxClear>
                            })}
                            <ComboboxTrigger root={&root} className={cx![styles::triggerButton, (open, styles::triggerButtonOpen)]}
                                aria-label={tr!("Open popup")} data-flx="ui.form.combobox.trigger-button">
                                {if is_loading {
                                    jsx!(<CircleNotchIcon weight="bold" className={styles::loadingIcon} data-flx="ui.form.combobox.loading-icon" />)
                                } else {
                                    jsx!(<CaretDownIcon weight="bold" className={styles::triggerIcon} data-flx="ui.form.combobox.trigger-icon" />)
                                }}
                            </ComboboxTrigger>
                        </div>
                    </div>
                </FocusRing>
                <ComboboxPortal root={&root} container={portal_host} data-flx="ui.form.combobox.portal">
                    <ComboboxPositioner root={&root} menuPlacement={menu_placement} popupClass={popup_class} popupStyle={popup_style}
                        className={styles::positioner} dir={dir.clone()} data-flx="ui.form.combobox.positioner">
                        <div role="status" aria-live="polite" aria-atomic="true" className={styles::emptyState}
                            data-flx="ui.form.combobox.empty-state">
                            {root.is_empty().then_some(empty_message)}
                        </div>
                        <Scroller className={styles::listScroller} contentClassName={styles::listScrollerContent} fade={false}
                            dir={dir} data-flx="ui.form.combobox.list-scroller">
                            <ComboboxList root={&root} className={styles::list} data-flx="ui.form.combobox.list">{items}</ComboboxList>
                        </Scroller>
                    </ComboboxPositioner>
                </ComboboxPortal>
                <input id={format!("{input_id}-hidden-input")} autocomplete={form_auto_complete} disabled={disabled}
                    value={selected_option.as_ref().map(|option| option.value_text().to_owned()).unwrap_or_default()}
                    style={visually_hidden(true)} tabIndex={-1} aria-hidden="true"
                    onFocus={move || if let Some(input) = input_ref.get() { let _ = input.focus(); }} />
            </div>
            {description.filter(|text| !text.is_empty()).map(|description| jsx! {
                <p className={cx![styles::description, (disabled, styles::disabled)]} data-flx="ui.form.combobox.description">{description}</p>
            })}
            {error.filter(|text| !text.is_empty()).map(|error| jsx! {
                <span className={styles::errorText} data-flx="ui.form.combobox.error-text">{error}</span>
            })}
        </div>
    }
}
