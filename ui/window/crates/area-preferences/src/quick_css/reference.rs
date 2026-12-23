// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssReference.tsx

use super::preferences::preferences;
use super::selectors::{on_screen_flx_values, semantic_attributes};
use super::variable_info::{is_color_variable, shown_value};
use crate::themes::commands::insert_into_quick_css_editor;
use crate::themes::token_groups::token_groups;
use base::tr;
use css::QuickCssReference as styles;
use icons::{CopyIcon, MagnifyingGlassIcon, PlusIcon};
use ui::action_menu::context_menu_icons::MoreOptionsVerticalIcon;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::text_copy_commands::write_clipboard_text;
use ui::commands::{context_menu_commands, toast_commands};
use ui::components::form::Input;
use ui_base::hooks::{use_text_overflow, TextOverflow};
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

fn copy(name: &'static str) {
    view::spawn(async move {
        if write_clipboard_text(name).await.is_ok() {
            toast_commands::success(tr!("Copied {text}.", text = name));
        }
    });
}
fn add_override(name: &str, value: &str) {
    insert_into_quick_css_editor(&format!(":root {{\n{}{name}: {value};\n}}\n", untracked(preferences).indent()));
}

fn open_menu(event: &MouseEvent, name: &'static str, value: Str) {
    let menu = move |on_close: Callback| {
        let copy = with!((on_close) move || {
            on_close.run();
            copy(name);
        });
        let add = with!((value) move || {
            on_close.run();
            add_override(name, &value);
        });
        let copy_icon = jsx! { <CopyIcon size={rem_from_px(16.0)} data-flx="theme-settings.quick-css-reference.variable-row.copy-icon" /> };
        let plus = jsx! { <PlusIcon size={rem_from_px(16.0)} data-flx="theme-settings.quick-css-reference.variable-row.plus-icon" /> };
        jsx! {
            <MenuGroup data-flx="theme-settings.quick-css-reference.variable-row.menu-group">
                <MenuItem icon={copy_icon} onClick={copy} data-flx="theme-settings.quick-css-reference.variable-row.copy">{tr!("Copy")}</MenuItem>
                <MenuItem icon={plus} onClick={add} data-flx="theme-settings.quick-css-reference.variable-row.add-override">
                    {tr!("Add an override")}
                </MenuItem>
            </MenuGroup>
        }
    };
    context_menu_commands::open_from_element_bottom_right(event, menu, Default::default());
}

#[component]
fn VariableRow(name: &'static str) -> Node {
    let value: Str = shown_value(name).into();
    let value_ref = use_ref(|| None::<HtmlElement>);
    let is_cut = use_text_overflow(value_ref, Some(&value), TextOverflow::default());
    let menu = with!((value) move |event: MouseEvent| open_menu(&event, name, value.clone()));
    jsx! {
        <li className={styles::row} data-flx="theme-settings.quick-css-reference.variable-row.row">
            <button type="button" className={styles::rowButton} onClick={move || insert_into_quick_css_editor(&format!("var({name})"))}
                data-flx="theme-settings.quick-css-reference.variable-row.insert">
                {(is_color_variable(name) && !value.is_empty()).then(|| jsx! {
                    <span className={styles::swatch} style={style! { "background" => value.clone() }} aria-hidden="true"
                        data-flx="theme-settings.quick-css-reference.variable-row.swatch" />
                })}
                <span className={styles::name} data-flx="theme-settings.quick-css-reference.variable-row.name">{name}</span>
                <Tooltip text={if is_cut { value.clone() } else { Str::default() }}>
                    <span ref={value_ref} className={styles::value} data-flx="theme-settings.quick-css-reference.variable-row.value">{&value}</span>
                </Tooltip>
            </button>
            <button type="button" className={styles::menuButton} aria-label={tr!("More options for {name}", name = name)} onClick={menu}
                data-flx="theme-settings.quick-css-reference.variable-row.menu-button">
                <MoreOptionsVerticalIcon size={16} data-flx="theme-settings.quick-css-reference.variable-row.more-options-icon" />
            </button>
        </li>
    }
}

#[component]
fn Selectors() -> Node {
    let on_screen = use_memo((), on_screen_flx_values);
    let attributes = semantic_attributes().into_iter().map(|(name, description)| jsx! {
        <li key={name} className={styles::row} data-flx="theme-settings.quick-css-reference.attribute-row">
            <button type="button" className={styles::rowButton} onClick={move || insert_into_quick_css_editor(&format!("[{name}]"))}
                data-flx="theme-settings.quick-css-reference.attribute-insert">
                <span className={styles::name} data-flx="theme-settings.quick-css-reference.attribute-name">{name}</span>
                <span className={styles::description} data-flx="theme-settings.quick-css-reference.attribute-description">{description}</span>
            </button>
        </li>
    });
    let on_screen = on_screen.into_iter().map(|value| {
        let insert = with!((value) move || {
            let indent = untracked(preferences).indent();
            insert_into_quick_css_editor(&format!("[data-flx=\"{value}\"] {{\n{indent}\n}}\n"));
        });
        jsx! {
            <li key={value.clone()} data-flx="theme-settings.quick-css-reference.on-screen-item">
                <button type="button" className={styles::code} onClick={insert} data-flx="theme-settings.quick-css-reference.on-screen-insert">
                    {value}
                </button>
            </li>
        }
    });
    jsx! {
        <section className={styles::section} data-flx="theme-settings.quick-css-reference.selectors">
            <h2 className={styles::heading} data-flx="theme-settings.quick-css-reference.selectors-heading">{tr!("Selectors")}</h2>
            <p className={styles::hint} data-flx="theme-settings.quick-css-reference.selectors-hint">
                {tr!("These attributes don't change between Relay updates.")}
            </p>
            <ul className={styles::list} data-flx="theme-settings.quick-css-reference.attribute-list">{attributes.collect::<Vec<_>>()}</ul>
            <h3 className={styles::groupHeading} data-flx="theme-settings.quick-css-reference.on-screen-heading">{tr!("On screen now")}</h3>
            <p className={styles::hint} data-flx="theme-settings.quick-css-reference.on-screen-hint">
                {tr!("Select one to add a rule for it to your CSS.")}
            </p>
            <ul className={styles::chips} data-flx="theme-settings.quick-css-reference.on-screen-list">{on_screen.collect::<Vec<_>>()}</ul>
        </section>
    }
}

#[component]
pub fn QuickCssReference() -> Node {
    let search = use_state(Str::default);
    let typed = search.get();
    let query = typed.trim().to_lowercase();
    let groups = token_groups().iter().filter_map(|group| {
        let rows: Vec<Node> = group.variables.iter().map(|variable| variable.name)
            .filter(|name| name.to_lowercase().contains(&query)).map(|name| jsx! { <VariableRow key={name} name={name} /> }).collect();
        (!rows.is_empty()).then(|| jsx! {
            <div key={group.id} className={styles::group} data-flx="theme-settings.quick-css-reference.group">
                <h3 className={styles::groupHeading} data-flx="theme-settings.quick-css-reference.group-heading">{group.label()}</h3>
                <ul className={styles::list} data-flx="theme-settings.quick-css-reference.group-list">{rows}</ul>
            </div>
        })
    });
    let groups: Vec<Node> = groups.collect();
    let glass = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(16.0)} weight="bold" data-flx="theme-settings.quick-css-reference.magnifying-glass-icon" />
    };
    jsx! {
        <div className={styles::root} data-flx="theme-settings.quick-css-reference.root">
            <section className={styles::section} data-flx="theme-settings.quick-css-reference.variables">
                <h2 className={styles::heading} data-flx="theme-settings.quick-css-reference.variables-heading">{tr!("Variables")}</h2>
                <p className={styles::hint} data-flx="theme-settings.quick-css-reference.variables-hint">
                    {tr!("Select a variable to add it to your CSS.")}
                </p>
                <Input value={typed.clone()} onChange={move |event: AnyEvent| search.set(event.value().into())} placeholder={tr!("Search variables")}
                    aria-label={tr!("Search variables")} leftIcon={glass} data-flx="theme-settings.quick-css-reference.search" />
                {groups.is_empty().then(|| jsx! {
                    <p className={styles::hint} data-flx="theme-settings.quick-css-reference.no-match">
                        {tr!("No variables match \"{query}\".", query = typed.trim())}
                    </p>
                })}
                {groups}
            </section>
            <Selectors />
        </div>
    }
}
