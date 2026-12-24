// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/components/modals/SearchProviderPickerModal.tsx

use base::tr;
use state::runtime_config;
use state::search::url_template_providers::{search_providers, SearchProviderMode};
use state::user::settings_utils::settings_constants::format_user_settings_path;
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// Asked once, before the first search.
#[component]
pub fn SearchProviderPickerModal(mode: SearchProviderMode, on_pick: Callback<Str>) -> Node {
    let store = search_providers(mode);
    let engines = store.engines.get();
    let first = move || {
        let known = store.effective_default_engine().or_else(|| store.engines.get().into_iter().next());
        known.map(|engine| engine.id).unwrap_or_default()
    };
    let selected = use_state(first);
    let has_selected = engines.iter().any(|engine| engine.id == selected.get());
    let confirm = move || {
        let id = selected.get();
        store.set_default_engine(&id);
        modal_commands::pop();
        on_pick.call(id);
    };
    let product = runtime_config().product_name();
    let path = format_user_settings_path("advanced_settings", None);
    let (title, label, confirm_label, description) = match mode {
        SearchProviderMode::Text => (
            tr!("Pick a web search provider"),
            tr!("Web search provider"),
            tr!("Search the web"),
            tr!("Choose where {PRODUCT_NAME} should search highlighted text. We'll remember your pick. You can change it or add your own provider later in {searchEnginesSettingsPath}.",
                PRODUCT_NAME = product, searchEnginesSettingsPath = path),
        ),
        SearchProviderMode::Image => (
            tr!("Pick a reverse image search provider"),
            tr!("Reverse image search provider"),
            tr!("Search"),
            tr!("Choose where {PRODUCT_NAME} should send images for reverse image search. We'll remember your pick. You can change it or add your own provider later in {searchEnginesSettingsPath}.",
                PRODUCT_NAME = product, searchEnginesSettingsPath = path),
        ),
        SearchProviderMode::Translate => (
            tr!("Pick a translation provider"),
            tr!("Translation provider"),
            tr!("Translate"),
            tr!("Choose where {PRODUCT_NAME} should send highlighted text for translation. We'll remember your pick. You can change it or add your own provider later in {searchEnginesSettingsPath}.",
                PRODUCT_NAME = product, searchEnginesSettingsPath = path),
        ),
    };
    let options: Vec<_> = engines.iter().map(|engine| ComboboxOption::new(&engine.id, &engine.name)).collect();
    jsx! {
        <modal::Root size={ModalSize::Small} data-flx="search.search-provider-picker-modal.modal-root">
            <modal::Header title={title} data-flx="search.search-provider-picker-modal.modal-header" />
            <modal::Content data-flx="search.search-provider-picker-modal.modal-content">
                <modal::ContentLayout data-flx="search.search-provider-picker-modal.modal-content-layout">
                    <modal::Description data-flx="search.search-provider-picker-modal.modal-description"><ui::Trans>{description}</ui::Trans></modal::Description>
                    <Combobox label={label} value={Some(selected.get())} options={options}
                        onChange={move |id: Option<Str>| selected.set(id.unwrap_or_default())}
                        data-flx="search.search-provider-picker-modal.select" />
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="search.search-provider-picker-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop}
                    data-flx="search.search-provider-picker-modal.button.close">{tr!("Cancel")}</Button>
                <Button variant={ButtonVariant::Primary} onClick={confirm} disabled={!has_selected}
                    data-flx="search.search-provider-picker-modal.button.confirm">{confirm_label}</Button>
            </modal::Footer>
        </modal::Root>
    }
}
