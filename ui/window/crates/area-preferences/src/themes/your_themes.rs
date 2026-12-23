// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/YourThemesSection.tsx

use super::commands::open_quick_css_editor;
use super::settings_state::{theme_settings, EditorTab};
use super::theme_details_modal::ThemeDetailsModal;
use super::{counted, edit_next_to_app, report, said_done, search_field, use_file_field};
use base::{texts, tr};
use css::ThemesTab as styles;
use icons::{ArrowDownIcon, ArrowUpIcon, CopyIcon, DownloadSimpleIcon, FileCssIcon, MagnifyingGlassIcon, PencilSimpleIcon, TrashIcon};
use shared::confirm_modal::ConfirmModal;
use std::rc::Rc;
use ui::action_menu::context_menu_icons::MoreOptionsVerticalIcon;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::{context_menu_commands, modal_commands};
use ui::components::form::Switch;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant, FocusRing};
use ui_base::theme::{move_enabled_theme, rem_from_px, set_theme_enabled, theme_library, ThemeLibraryTheme};
use view::prelude::*;
use view::web::File;

const SEARCH_THRESHOLD: usize = 5;

fn matches_search(theme: &ThemeLibraryTheme, query: &str) -> bool {
    let found = |text: &Str| text.to_lowercase().contains(query);
    found(&theme.name) || found(&theme.description) || found(&theme.file_name) || theme.tags.iter().any(found)
}

/// Those that are on come first, in their order.
fn visible_themes(themes: &[Rc<ThemeLibraryTheme>], enabled_ids: &[Str], query: &str) -> Vec<Rc<ThemeLibraryTheme>> {
    let mut visible: Vec<_> = themes.iter().filter(|theme| query.is_empty() || matches_search(theme, query)).cloned().collect();
    visible.sort_by_key(|theme| enabled_ids.iter().position(|id| *id == theme.id).unwrap_or(usize::MAX));
    visible
}

fn ask_to_delete(id: Str, label: Str) {
    modal_commands::push(move || {
        let id = id.clone();
        let label = label.clone();
        let delete = move |_| {
            let id = id.clone();
            view::spawn(async move { theme_library().delete_theme(&id).await });
            None
        };
        jsx! {
            <ConfirmModal title={tr!("Delete theme?")} description={tr!("This removes \"{themeName}\" from this device.", themeName = label)}
                primaryText={tr!("Delete theme")} primaryVariant={ButtonVariant::Danger} secondaryText={texts::CANCEL} onPrimary={delete} />
        }
    });
}

fn theme_export_file_name(file_name: &str) -> String {
    if file_name.to_lowercase().ends_with(".css") { file_name.to_owned() } else { format!("{file_name}.css") }
}

fn open_menu(theme: &Rc<ThemeLibraryTheme>, event: &MouseEvent) {
    let theme = theme.clone();
    let menu = move |on_close: Callback| {
        let enabled_ids = theme_library().enabled_ids();
        let at = enabled_ids.iter().position(|id| *id == theme.id);
        let item = |icon: Node, label: Str, danger: bool, name: &str, act: fn(&Rc<ThemeLibraryTheme>)| {
            let select = with!((theme, on_close) move || {
                on_close.run();
                act(&theme);
            });
            jsx! {
                <MenuItem icon={icon} danger={danger} onClick={select}
                    data-flx={format!("theme-settings.your-themes-section.open-menu.menu-item.{name}")}>{label}</MenuItem>
            }
        };
        jsx! {
            <>
                <MenuGroup data-flx="theme-settings.your-themes-section.open-menu.menu-group">
                    {item(jsx! { <PencilSimpleIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.open-menu.pencil-simple-icon" /> },
                        tr!("Edit details"), false, "select", |theme| {
                            let id = theme.id.clone();
                            modal_commands::push(move || jsx! { <ThemeDetailsModal themeId={&id} /> });
                        })}
                    {item(jsx! { <FileCssIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.open-menu.file-css-icon" /> },
                        tr!("Edit CSS"), false, "select", |theme| open_quick_css_editor(Some(theme.id.clone())))}
                    {at.is_some_and(|at| at > 0).then(|| item(
                        jsx! { <ArrowUpIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.open-menu.arrow-up-icon" /> },
                        tr!("Move up"), false, "move-up", |theme| move_enabled_theme(&theme.id, true)))}
                    {at.is_some_and(|at| at + 1 < enabled_ids.len()).then(|| item(
                        jsx! { <ArrowDownIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.open-menu.arrow-down-icon" /> },
                        tr!("Move down"), false, "move-down", |theme| move_enabled_theme(&theme.id, false)))}
                    {item(jsx! { <DownloadSimpleIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.open-menu.download-simple-icon" /> },
                        tr!("Export"), false, "select--4", |theme| {
                            shared::save_text::save_text_file(&theme.css, theme_export_file_name(&theme.file_name), "text/css;charset=utf-8");
                        })}
                    {item(jsx! { <CopyIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.open-menu.copy-icon" /> },
                        tr!("Duplicate"), false, "select--5", |theme| {
                            let id = theme.id.clone();
                            view::spawn(async move { drop(theme_library().duplicate_theme(&id).await) });
                        })}
                </MenuGroup>
                <MenuGroup data-flx="theme-settings.your-themes-section.open-menu.menu-group--2">
                    {item(jsx! { <TrashIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.open-menu.trash-icon" /> },
                        tr!("Delete theme"), true, "select--6", |theme| ask_to_delete(theme.id.clone(), theme.label().clone()))}
                </MenuGroup>
            </>
        }
    };
    context_menu_commands::open_from_element_bottom_right(event, menu, Default::default());
}

#[component]
fn ThemeRow(theme: Rc<ThemeLibraryTheme>) -> Node {
    let enabled = theme_library().enabled_ids().contains(&theme.id);
    let label = theme.label().clone();
    let id = theme.id.clone();
    let switch = move |on: bool| set_theme_enabled(&id, on);
    let file_name = theme.file_name.clone();
    jsx! {
        <div className={styles::row} data-flx="theme-settings.your-themes-section.theme-row.row">
            <div className={styles::rowText} data-flx="theme-settings.your-themes-section.theme-row.row-text">
                <span className={styles::rowLabel} data-flx="theme-settings.your-themes-section.theme-row.row-label">{&label}</span>
                <span className={styles::rowMeta} data-flx="theme-settings.your-themes-section.theme-row.row-meta">{file_name}</span>
            </div>
            <div className={styles::rowControls} data-flx="theme-settings.your-themes-section.theme-row.row-controls">
                <Switch compact ariaLabel={tr!("Enable {themeName}", themeName = &label)} value={enabled} onChange={switch}
                    data-flx="theme-settings.your-themes-section.theme-row.switch" />
                <FocusRing offset={-2.0}>
                    <button type="button" className={styles::iconButton} aria-label={tr!("Options for {themeName}", themeName = &label)}
                        onClick={move |event: MouseEvent| open_menu(&theme, &event)}
                        data-flx="theme-settings.your-themes-section.theme-row.icon-button.open-menu">
                        <MoreOptionsVerticalIcon size={18} data-flx="theme-settings.your-themes-section.theme-row.more-options-vertical-icon" />
                    </button>
                </FocusRing>
            </div>
        </div>
    }
}

fn import_css(files: Vec<File>) {
    view::spawn(async move {
        match theme_library().import_css_files(files).await {
            Ok(imported) => said_done(tr!("Imported {files}.", files = counted(imported.len(), "theme file", "theme files"))),
            Err(failed) => report(failed),
        }
    });
}

#[component]
pub fn YourThemesSection() -> Node {
    let import = use_file_field(
        ".css,text/css,text/plain",
        true,
        "theme-settings.your-themes-section.input.import-css.file",
        import_css,
    );
    let themes = theme_library().themes();
    let search = theme_settings().library_search.get();
    let query = search.trim().to_lowercase();
    let show_search = themes.len() > SEARCH_THRESHOLD;
    let searching = show_search && !query.is_empty();
    let visible = visible_themes(&themes, &theme_library().enabled_ids(), if searching { &query } else { "" });
    let rows: Vec<Node> = visible.into_iter().map(|theme| jsx! { <ThemeRow key={&theme.id} theme={theme.clone()} /> }).collect();
    let open = import.open;
    let css_icon = jsx! { <FileCssIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.file-css-icon" /> };
    let actions = jsx! {
        <>
            <Button variant={ButtonVariant::Secondary} small leftIcon={css_icon} onClick={move || open.run()}
                data-flx="theme-settings.your-themes-section.button.import-desktop-css">{crate::said("Import CSS")}</Button>
            {edit_next_to_app(EditorTab::Themes)}
            {import.node}
        </>
    };
    let glass = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(16.0)} data-flx="theme-settings.your-themes-section.magnifying-glass-icon" />
    };
    jsx! {
        <SettingsSection id="your-themes" title={tr!("Your themes")} actions={actions}
            description={tr!("Themes you import from CSS files. The ones you turn on are added on top of the base theme in the order shown.")}>
            {show_search.then(|| search_field(search, tr!("Search themes…"), glass,
                "theme-settings.your-themes-section.search-input.set-library-search", |text| theme_settings().library_search.set(text)))}
            {if rows.is_empty() {
                let (title, note) = if searching {
                    (tr!("No themes match your search."), tr!("Try a different name or clear the search."))
                } else {
                    (tr!("No themes saved yet."), tr!("Import a .css file to get started, or write your own CSS in quick CSS."))
                };
                jsx! {
                    <div className={styles::empty} data-flx="theme-settings.your-themes-section.empty">
                        <p className={styles::emptyTitle} data-flx="theme-settings.your-themes-section.empty-title">{title}</p>
                        <p className={styles::note} data-flx="theme-settings.your-themes-section.note">{note}</p>
                        {(!searching).then(|| jsx! {
                            <div data-flx="theme-settings.your-themes-section.empty-actions">
                                <Button variant={ButtonVariant::Secondary} small onClick={|| open_quick_css_editor(None)}
                                    data-flx="theme-settings.your-themes-section.button.write-quick-css">{tr!("Write quick CSS")}</Button>
                            </div>
                        })}
                    </div>
                }
            } else {
                jsx! { <div className={styles::list} data-flx="theme-settings.your-themes-section.list">{rows}</div> }
            }}
        </SettingsSection>
    }
}
