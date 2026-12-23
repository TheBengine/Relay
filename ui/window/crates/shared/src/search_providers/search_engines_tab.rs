// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/chat_settings_tab/SearchEnginesTab.tsx

use super::add_custom_search_engine_modal::AddCustomSearchEngineModal;
use crate::confirm_modal::ConfirmModal;
use base::tr;
use css::SearchEnginesTab as styles;
use icons::{TrashIcon, Weight};
use state::search::url_template_providers::{search_providers, SearchProviderMode, UrlTemplateProvider};
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::components::switch_group::{SwitchGroup, SwitchGroupItem};
use ui::dialogs::shared::SettingsTabSection;
use ui::{Button, ButtonVariant, Trans};
use ui_base::theme::rem_from_px;
use view::prelude::*;

struct Texts {
    default_title: Str,
    default_description: Str,
    built_in_title: Str,
    built_in_description: Str,
    custom_title: Str,
    custom_description: Node,
    add_label: Str,
    no_engines: Str,
    confirm_title: Str,
}

fn texts(mode: SearchProviderMode) -> Texts {
    const PLACE: &str = "user.chat-settings-tab.search-engines-tab";
    match mode {
        SearchProviderMode::Text => Texts {
            default_title: tr!("Default search engine"),
            default_description: tr!("Choose which search engine is used by default when searching selected text."),
            built_in_title: tr!("Built-in search engines"),
            built_in_description: tr!("Enable or disable built-in search engines. Enabled engines appear in the message context menu when text is selected."),
            custom_title: tr!("Custom search engines"),
            custom_description: jsx! {
                <>
                    <Trans>"Add your own search engines with a custom URL pattern. Use "</Trans>
                    <code data-flx={format!("{PLACE}.text-search-engines-content.code")}>"{query}"</code>
                    <Trans>" as a placeholder for the search text."</Trans>
                </>
            },
            add_label: tr!("Add search engine"),
            no_engines: tr!("Enable at least one search engine below."),
            confirm_title: tr!("Remove search engine"),
        },
        SearchProviderMode::Translate => Texts {
            default_title: tr!("Default translator"),
            default_description: tr!("Choose which translator is used by default when translating selected text."),
            built_in_title: tr!("Built-in translators"),
            built_in_description: tr!("Enable or disable built-in translators. Enabled translators appear in the message context menu when text is selected."),
            custom_title: tr!("Custom translators"),
            custom_description: jsx! {
                <>
                    <Trans>"Add your own translators with a custom URL pattern. Use "</Trans>
                    <code data-flx={format!("{PLACE}.translators-content.code")}>"{query}"</code>
                    <Trans>" as a placeholder for the text to translate."</Trans>
                </>
            },
            add_label: tr!("Add translator"),
            no_engines: tr!("Enable at least one translator below."),
            confirm_title: tr!("Remove translator"),
        },
        SearchProviderMode::Image => Texts {
            default_title: tr!("Default reverse image search"),
            default_description: tr!("Choose which reverse image search service is used by default when searching an image."),
            built_in_title: tr!("Built-in reverse image search"),
            built_in_description: tr!("Enable or disable built-in reverse image search providers. Enabled providers appear in the context menu of images, avatars, banners, stickers, and emoji."),
            custom_title: tr!("Custom reverse image search"),
            custom_description: jsx! {
                <>
                    <Trans>"Add your own reverse image search providers with a custom URL pattern. Use "</Trans>
                    <code data-flx={format!("{PLACE}.reverse-image-search-content.code")}>"{url}"</code>
                    <Trans>" as a placeholder for the image URL."</Trans>
                </>
            },
            add_label: tr!("Add reverse image search"),
            no_engines: tr!("Enable at least one reverse image search provider below."),
            confirm_title: tr!("Remove reverse image search"),
        },
    }
}

fn confirm_removal(mode: SearchProviderMode, engine: UrlTemplateProvider) {
    modal_commands::push(move || {
        let id = engine.id.clone();
        let description = jsx! {
            <>
                <Trans>"Are you sure you want to remove "</Trans>
                <strong data-flx="user.chat-settings-tab.search-engines-tab.handle-remove-custom-engine.strong">{&engine.name}</strong>
                <Trans>"?"</Trans>
            </>
        };
        let remove = move |_: bool| {
            search_providers(mode).remove_custom_engine(&id);
            None
        };
        jsx! {
            <ConfirmModal title={texts(mode).confirm_title} description={description} primaryText={tr!("Remove")}
                primaryVariant={ButtonVariant::Danger} onPrimary={remove} />
        }
    });
}

fn custom_row(mode: SearchProviderMode, engine: UrlTemplateProvider) -> Node {
    let id = engine.id.clone();
    let edit = with!((engine) move || {
        let engine = engine.clone();
        modal_commands::push(move || jsx! { <AddCustomSearchEngineModal mode={mode} editing={Some(engine.clone())} /> });
    });
    let remove = with!((engine) move || confirm_removal(mode, engine.clone()));
    jsx! {
        <div key={&engine.id} className={styles::customEngineRow}
            data-flx="user.chat-settings-tab.search-engines-tab.engine-section.custom-engine-row">
            <SwitchGroupItem label={&engine.name} value={engine.enabled} onChange={move |on: bool| search_providers(mode).set_enabled(&id, on)} />
            <div className={styles::customEngineActions}
                data-flx="user.chat-settings-tab.search-engines-tab.engine-section.custom-engine-actions">
                <button type="button" className={styles::editButton} onClick={edit} aria-label={tr!("Edit {engineName}", engineName = engine.name.clone())}
                    data-flx="user.chat-settings-tab.search-engines-tab.engine-section.edit-button.edit-custom-engine">
                    {tr!("Edit")}
                </button>
                <button type="button" className={styles::removeButton} onClick={remove}
                    aria-label={tr!("Remove {engineName}", engineName = engine.name.clone())}
                    data-flx="user.chat-settings-tab.search-engines-tab.engine-section.remove-button.remove-custom-engine">
                    <TrashIcon size={rem_from_px(16.0)} weight={Weight::Fill}
                        data-flx="user.chat-settings-tab.search-engines-tab.engine-section.trash-icon" />
                </button>
            </div>
        </div>
    }
}

/// `TextSearchEnginesContent`, `TranslatorsContent` and `ReverseImageSearchContent`: inside the window that a row of the
/// advanced settings opens.
#[component]
pub fn SearchProvidersContent(mode: SearchProviderMode) -> Node {
    let store = search_providers(mode);
    let texts = texts(mode);
    let enabled = store.enabled_engines();
    let options: Vec<_> = enabled.iter().map(|engine| ComboboxOption::new(&engine.id, &engine.name)).collect();
    let (built_in, custom): (Vec<_>, Vec<_>) = store.engines.get().into_iter().partition(|engine| engine.is_built_in);
    let built_in: Vec<Node> = built_in
        .into_iter()
        .map(|engine| {
            let id = engine.id.clone();
            jsx! {
                <SwitchGroupItem key={&engine.id} label={&engine.name} value={engine.enabled}
                    onChange={move |on: bool| store.set_enabled(&id, on)} />
            }
        })
        .collect();
    let has_custom = !custom.is_empty();
    let custom: Vec<Node> = custom.into_iter().map(|engine| custom_row(mode, engine)).collect();
    let add = move || modal_commands::push(move || jsx! { <AddCustomSearchEngineModal mode={mode} /> });
    jsx! {
        <>
            <SettingsTabSection title={texts.default_title} description={texts.default_description}>
                {if enabled.is_empty() {
                    jsx! {
                        <p className={styles::noEnginesText} data-flx="user.chat-settings-tab.search-engines-tab.engine-section.no-engines-text">
                            {texts.no_engines}
                        </p>
                    }
                } else {
                    jsx! {
                        <Combobox value={Some(store.default_engine().map(|engine| engine.id).unwrap_or_default())} options={options}
                            onChange={move |id: Option<Str>| store.set_default_engine(&id.unwrap_or_default())}
                            data-flx="user.chat-settings-tab.search-engines-tab.engine-section.select.set-default-engine" />
                    }
                }}
            </SettingsTabSection>
            <SettingsTabSection title={texts.built_in_title} description={texts.built_in_description}>
                <SwitchGroup>{built_in}</SwitchGroup>
            </SettingsTabSection>
            <SettingsTabSection title={texts.custom_title} description={texts.custom_description}>
                {has_custom.then(|| jsx! { <SwitchGroup>{custom}</SwitchGroup> })}
                <div className={styles::newEngineButtonContainer}
                    data-flx="user.chat-settings-tab.search-engines-tab.engine-section.add-button-container">
                    <Button variant={ButtonVariant::Secondary} small onClick={add}
                        data-flx="user.chat-settings-tab.search-engines-tab.engine-section.button.add-custom-engine">
                        {texts.add_label}
                    </Button>
                </div>
            </SettingsTabSection>
        </>
    }
}
