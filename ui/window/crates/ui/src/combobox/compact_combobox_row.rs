// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/components/CompactComboboxRow.tsx

use super::{Combobox, ComboboxDensity, ComboboxOption};
use css::CompactComboboxRow as styles;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CompactComboboxWidth {
    Small,
    #[default]
    Medium,
    Large,
    Wide,
}
impl CompactComboboxWidth {
    fn class_name(self) -> &'static str {
        match self {
            Self::Small => styles::comboboxWrapSmall,
            Self::Medium => styles::comboboxWrapMedium,
            Self::Large => styles::comboboxWrapLarge,
            Self::Wide => styles::comboboxWrapWide,
        }
    }
}

/// A row of settings: a name at the left, a [`Combobox`] at the right.
#[component]
pub fn CompactComboboxRow(
    label: Node,
    description: Node,
    action: Node,
    value: Option<Str>,
    options: Vec<ComboboxOption>,
    on_change: Callback<Option<Str>>,
    disabled: bool,
    #[default(true)] is_searchable: bool,
    placeholder: Option<Str>,
    is_loading: bool,
    is_clearable: bool,
    auto_select_exact_match: bool,
    auto_select_value_from_input: Option<Callback<(Str, Vec<ComboboxOption>), Option<Str>>>,
    filter_option: Option<Callback<(ComboboxOption, Str), bool>>,
    menu_min_width: Option<f64>,
    #[default(CompactComboboxWidth::Medium)] control_width: CompactComboboxWidth,
    render_option: Option<Callback<(ComboboxOption, bool), Node>>,
    render_value: Option<Callback<ComboboxOption, Node>>,
    class_name: Option<Str>,
    data_flx: Str,
    /// `aria-label`.
    #[rest] rest: Attrs,
) -> Node {
    let id = use_id();
    let selected = options.iter().find(|option| option.value == value).map(|option| option.label.clone());
    let sizing_label = selected.or(placeholder.clone()).unwrap_or_default();
    let width = format!("{}ch", base::text::utf16_len(&sizing_label));
    jsx! {
        <div className={cx![styles::row, class_name]} data-flx={format!("{data_flx}.row")}>
            <div className={styles::text} data-flx={format!("{data_flx}.text")}>
                <div className={styles::titleRow} data-flx={format!("{data_flx}.title-row")}>
                    <label htmlFor={&id} className={cx![styles::label, (disabled, styles::disabled)]} data-flx={format!("{data_flx}.label")}>
                        {label}
                    </label>
                    {(!action.is_empty()).then(|| jsx!(<div className={styles::action} data-flx={format!("{data_flx}.action")}>{action}</div>))}
                </div>
                {(!description.is_empty()).then(|| jsx! {
                    <p className={cx![styles::description, (disabled, styles::disabled)]} data-flx={format!("{data_flx}.description")}>
                        {description}
                    </p>
                })}
            </div>
            <div className={cx![styles::comboboxWrap, control_width.class_name()]} style={style! { "--compact-combobox-content-width" => width }}
                data-flx={format!("{data_flx}.select-wrap")}>
                <Combobox
                    id={id}
                    value={value}
                    options={options}
                    onChange={on_change}
                    disabled={disabled}
                    className={styles::combobox}
                    density={ComboboxDensity::Compact}
                    isSearchable={is_searchable}
                    placeholder={placeholder}
                    isLoading={is_loading}
                    isClearable={is_clearable}
                    autoSelectExactMatch={auto_select_exact_match}
                    autoSelectValueFromInput={auto_select_value_from_input}
                    filterOption={filter_option}
                    menuMinWidth={menu_min_width}
                    wrapMenuText
                    renderOption={render_option}
                    renderValue={render_value}
                    aria-label={rest.text("aria-label")}
                    data-flx={data_flx}
                />
            </div>
        </div>
    }
}
