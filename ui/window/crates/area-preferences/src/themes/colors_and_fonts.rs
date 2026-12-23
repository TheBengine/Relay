// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/ColorsAndFontsSection.tsx

use super::css_variables::{extract_theme_variable_overrides, remove_theme_variable_overrides, update_css_for_variable};
use super::edit_next_to_app;
use super::settings_state::{theme_settings, EditorTab};
use super::token_groups::{matches_search, token_groups};
use super::token_row::TokenRow;
use base::{texts, tr};
use css::ThemesTab as styles;
use icons::{MagnifyingGlassIcon, Weight};
use shared::confirm_modal::ConfirmModal;
use ui::accordion::Accordion;
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use ui_base::theme::{rem_from_px, set_custom_theme_css, theme, theme_profile, ThemeType, ThemeVariable};
use view::prelude::*;

/// Empty CSS is no CSS.
pub fn write_css(css: String) {
    set_custom_theme_css((!css.trim().is_empty()).then(|| css.into()));
}
fn quick_css() -> Str {
    theme_profile().custom_theme_css().unwrap_or_default()
}

fn clear_all() {
    modal_commands::push(|| {
        let clear = |_| {
            write_css(remove_theme_variable_overrides(&untracked(quick_css)));
            None
        };
        jsx! {
            <ConfirmModal title={tr!("Clear all colour and font changes?")}
                description={tr!("This removes every colour, font and size change. Saved themes and the rest of your quick CSS stay.")}
                primaryText={tr!("Clear all changes")} primaryVariant={ButtonVariant::Danger} secondaryText={texts::CANCEL} onPrimary={clear} />
        }
    });
}

#[component]
pub fn ColorsAndFontsSection() -> Node {
    let css = quick_css();
    let overrides = use_memo(css.clone(), || std::rc::Rc::new(extract_theme_variable_overrides(&css)));
    let is_light = theme().effective_theme() == ThemeType::Light;
    let search = theme_settings().token_search.get();
    let query = search.trim().to_lowercase();
    let searching = !query.is_empty();
    // While searching all groups start open, for each search anew.
    let search_collapsed = use_state(|| (String::new(), Vec::<&'static str>::new()));
    let collapsed = search_collapsed.with(|(of, groups)| if *of == query { groups.clone() } else { Vec::new() });
    let set_expanded = |id: &'static str| {
        with!((collapsed, query) move |expanded: bool| {
            if query.is_empty() {
                return theme_settings().set_group_expanded(id, expanded);
            }
            let mut groups = collapsed.clone();
            groups.retain(|group| *group != id);
            if !expanded {
                groups.push(id);
            }
            search_collapsed.set((query.clone(), groups));
        })
    };
    let row = |variable: &'static ThemeVariable| {
        let name = variable.name;
        let change = move |value: Option<Str>| write_css(update_css_for_variable(&untracked(quick_css), name, value.as_deref()));
        let current = overrides.get(name).cloned().unwrap_or_default();
        let default_value = if is_light { variable.light } else { variable.dark };
        jsx! { <TokenRow key={name} name={name} kind={variable.kind} currentValue={current} defaultValue={default_value} onChange={change} /> }
    };
    let groups = token_groups().iter().filter_map(|group| {
        let variables: Vec<_> =
            group.variables.iter().copied().filter(|variable| !searching || matches_search(variable, &query)).collect();
        if variables.is_empty() {
            return None;
        }
        let expanded = if searching { !collapsed.contains(&group.id) } else { theme_settings().is_group_expanded(group.id) };
        let title = jsx! {
            <>
                {group.label()}
                <span className={styles::groupCount} data-flx="theme-settings.colors-and-fonts-section.group-count">{variables.len()}</span>
            </>
        };
        // The rows of a closed group are there too in the source, where closing only hides them; the accordion decides.
        let rows: Vec<Node> = if expanded { variables.into_iter().map(row).collect() } else { Vec::new() };
        Some(jsx! {
            <Accordion key={group.id} id={format!("theme-token-group-{}", group.id)} title={title} expanded={expanded}
                onExpandedChange={set_expanded(group.id)} compact>{rows}</Accordion>
        })
    });
    let groups: Vec<Node> = groups.collect();
    let changed = overrides.len();
    let actions = jsx! {
        <>
            {(changed > 0).then(|| jsx! {
                <>
                    <span className={styles::changedCount} data-flx="theme-settings.colors-and-fonts-section.changed-count">
                        {tr!("{count} changed", count = changed)}
                    </span>
                    <Button variant={ButtonVariant::Secondary} small onClick={clear_all}
                        data-flx="theme-settings.colors-and-fonts-section.button.clear-all">{tr!("Clear all changes")}</Button>
                </>
            })}
            {edit_next_to_app(EditorTab::Colors)}
        </>
    };
    let glass = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="theme-settings.colors-and-fonts-section.magnifying-glass-icon" />
    };
    jsx! {
        <SettingsSection id="colors-and-fonts" title={tr!("Colours and fonts")} actions={actions}
            description={tr!("Change single colours and fonts of the base theme. Your changes are saved in the quick CSS of the theme you're editing.")}>
            <Input className={styles::searchInput} value={&search} onChange={|event: AnyEvent| theme_settings().token_search.set(event.value().into())}
                placeholder={tr!("Search colours and fonts…")} aria-label={tr!("Search colours and fonts…")} leftIcon={glass}
                data-flx="theme-settings.colors-and-fonts-section.search-input.set-token-search" />
            {if groups.is_empty() {
                jsx! {
                    <div className={styles::empty} data-flx="theme-settings.colors-and-fonts-section.empty">
                        <p className={styles::emptyTitle} data-flx="theme-settings.colors-and-fonts-section.empty-title">
                            {tr!("Nothing matches \"{searchQuery}\".", searchQuery = search.trim())}
                        </p>
                        <p className={styles::note} data-flx="theme-settings.colors-and-fonts-section.note">
                            {tr!("Try a different name or clear the search.")}
                        </p>
                        <div data-flx="theme-settings.colors-and-fonts-section.clear-search">
                            <Button variant={ButtonVariant::Secondary} small onClick={|| theme_settings().token_search.set(Str::default())}
                                data-flx="theme-settings.colors-and-fonts-section.button.clear-search">{texts::CLEAR_SEARCH}</Button>
                        </div>
                    </div>
                }
            } else {
                jsx! { <div className={styles::list} data-flx="theme-settings.colors-and-fonts-section.list">{groups}</div> }
            }}
        </SettingsSection>
    }
}
