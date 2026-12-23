// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/chat_settings_tab/SearchEnginesTab.tsx

use super::add_custom_search_engine_modal::AddCustomSearchEngineModal;
use base::tr;
use css::SearchEnginesTab as styles;
use icons::{TrashIcon, Weight};
use shared::confirm_modal::{ConfirmModal, Work};
use state::search::url_template_providers::{search_providers, SearchProviderMode, UrlTemplateProvider};
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::components::switch_group::{SwitchGroup, SwitchGroupItem};
use ui::dialogs::shared::SettingsTabSection;
use ui::{Button, ButtonVariant, Trans};
use ui_base::theme::rem_from_px;
use view::prelude::*;

struct Texts {
    default: (&'static str, &'static str),
    built_in: (&'static str, &'static str),
    /// The title, and the sentence around the placeholder.
    custom: (&'static str, [&'static str; 2]),
    add: &'static str,
    none: &'static str,
    remove: &'static str,
}

const fn texts(kind: SearchProviderMode) -> Texts {
    match kind {
        SearchProviderMode::Text => Texts {
            default: ("Default search engine", "Choose which search engine is used by default when searching selected text."),
            built_in: (
                "Built-in search engines",
                "Enable or disable built-in search engines. Enabled engines appear in the message context menu when text is selected.",
            ),
            custom: (
                "Custom search engines",
                ["Add your own search engines with a custom URL pattern. Use ", " as a placeholder for the search text."],
            ),
            add: "Add search engine",
            none: "Enable at least one search engine below.",
            remove: "Remove search engine",
        },
        SearchProviderMode::Translate => Texts {
            default: ("Default translator", "Choose which translator is used by default when translating selected text."),
            built_in: (
                "Built-in translators",
                "Enable or disable built-in translators. Enabled translators appear in the message context menu when text is selected.",
            ),
            custom: (
                "Custom translators",
                ["Add your own translators with a custom URL pattern. Use ", " as a placeholder for the text to translate."],
            ),
            add: "Add translator",
            none: "Enable at least one translator below.",
            remove: "Remove translator",
        },
        SearchProviderMode::Image => Texts {
            default: (
                "Default reverse image search",
                "Choose which reverse image search service is used by default when searching an image.",
            ),
            built_in: (
                "Built-in reverse image search",
                "Enable or disable built-in reverse image search providers. Enabled providers appear in the context menu of images, \
                 avatars, banners, stickers, and emoji.",
            ),
            custom: (
                "Custom reverse image search",
                ["Add your own reverse image search providers with a custom URL pattern. Use ", " as a placeholder for the image URL."],
            ),
            add: "Add reverse image search",
            none: "Enable at least one reverse image search provider below.",
            remove: "Remove reverse image search",
        },
    }
}

fn flx(part: &str) -> String {
    format!("user.chat-settings-tab.search-engines-tab.engine-section.{part}")
}

fn ask_remove(kind: SearchProviderMode, engine: UrlTemplateProvider) {
    modal_commands::push(move || {
        let id = engine.id.clone();
        let remove = move |_: bool| -> Option<Work> {
            search_providers(kind).remove_custom_engine(&id);
            None
        };
        jsx! {
            <ConfirmModal title={texts(kind).remove} primaryText={tr!("Remove")} primaryVariant={ButtonVariant::Danger} onPrimary={remove}
                description={jsx! { <Trans>"Are you sure you want to remove "<strong>{engine.name.clone()}</strong>"?"</Trans> }} />
        }
    });
}

#[component]
pub fn EngineSections(kind: SearchProviderMode) -> Node {
    let store = search_providers(kind);
    let texts = texts(kind);
    let (built_in, custom): (Vec<_>, Vec<_>) = store.engines.get().into_iter().partition(|engine| engine.is_built_in);
    let options: Vec<_> = store.enabled_engines().into_iter().map(|engine| ComboboxOption::new(engine.id, engine.name)).collect();
    let item = |engine: &UrlTemplateProvider| {
        let id = engine.id.clone();
        jsx! {
            <SwitchGroupItem key={engine.id.clone()} label={engine.name.clone()} value={engine.enabled}
                onChange={move |on: bool| store.set_enabled(&id, on)} />
        }
    };
    let custom_row = |engine: &UrlTemplateProvider| {
        let shown = item(engine);
        let engine = engine.clone();
        let edit = with!((engine) move || {
            modal_commands::push(with!((engine) move || jsx! { <AddCustomSearchEngineModal kind={kind} editing={engine.clone()} /> }));
        });
        let name = engine.name.clone();
        jsx! {
            <div key={engine.id.clone()} className={styles::customEngineRow} data-flx={flx("custom-engine-row")}>
                {shown}
                <div className={styles::customEngineActions} data-flx={flx("custom-engine-actions")}>
                    <button type="button" className={styles::editButton} onClick={edit} aria-label={tr!("Edit {engineName}", engineName = name.clone())}
                        data-flx={flx("edit-button.edit-custom-engine")}>{tr!("Edit")}</button>
                    <button type="button" className={styles::removeButton} onClick={with!((engine) move || ask_remove(kind, engine.clone()))}
                        aria-label={tr!("Remove {engineName}", engineName = name)} data-flx={flx("remove-button.remove-custom-engine")}>
                        <TrashIcon size={rem_from_px(16.0)} weight={Weight::Fill} data-flx={flx("trash-icon")} />
                    </button>
                </div>
            </div>
        }
    };
    let add = move || {
        modal_commands::push(move || jsx! { <AddCustomSearchEngineModal kind={kind} /> });
    };
    let choose = move |id: Option<Str>| {
        if let Some(id) = id {
            store.set_default_engine(&id);
        }
    };
    let [before, after] = texts.custom.1;
    let about_custom = jsx! { <Trans>{before}<code>{kind.placeholder()}</code>{after}</Trans> };
    jsx! {
        <>
            <SettingsTabSection title={texts.default.0} description={texts.default.1} data-flx={flx("settings-tab-section")}>
                {if options.is_empty() {
                    jsx! { <p className={styles::noEnginesText} data-flx={flx("no-engines-text")}>{texts.none}</p> }
                } else {
                    let value = store.default_engine().map(|engine| engine.id).unwrap_or_default();
                    jsx! { <Combobox value={value} options={options} onChange={choose} data-flx={flx("select.set-default-engine")} /> }
                }}
            </SettingsTabSection>
            <SettingsTabSection title={texts.built_in.0} description={texts.built_in.1} data-flx={flx("settings-tab-section--2")}>
                <SwitchGroup>{built_in.iter().map(item).collect::<Vec<_>>()}</SwitchGroup>
            </SettingsTabSection>
            <SettingsTabSection title={texts.custom.0} description={about_custom} data-flx={flx("settings-tab-section--3")}>
                {(!custom.is_empty()).then(|| jsx! { <SwitchGroup>{custom.iter().map(custom_row).collect::<Vec<_>>()}</SwitchGroup> })}
                <div className={styles::newEngineButtonContainer} data-flx={flx("add-button-container")}>
                    <Button variant={ButtonVariant::Secondary} small onClick={add} data-flx={flx("button.add-custom-engine")}>{texts.add}</Button>
                </div>
            </SettingsTabSection>
        </>
    }
}
