// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/chat_settings_tab/AddCustomSearchEngineModal.tsx

use base::tr;
use state::app::i18n_display_constants::EXAMPLE_URL;
use state::search::url_template_providers::{search_providers, SearchProviderMode, UrlTemplateProvider};
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

fn check(mode: SearchProviderMode, name: &str, url: &str) -> Result<(), Str> {
    if name.is_empty() {
        return Err(tr!("Name is required."));
    }
    if url.is_empty() {
        return Err(tr!("URL pattern is required."));
    }
    if !url.contains(mode.placeholder()) {
        return Err(match mode {
            SearchProviderMode::Image => tr!("URL pattern must contain the {url} placeholder.", url = "{url}"),
            _ => tr!("URL pattern must contain the {query} placeholder.", query = "{query}"),
        });
    }
    web::Url::new(&url.replacen(mode.placeholder(), "test", 1)).map_err(|_| tr!("URL pattern must be a valid URL."))?;
    Ok(())
}

/// With `editing` it changes that one.
#[component]
pub fn AddCustomSearchEngineModal(mode: SearchProviderMode, editing: Option<UrlTemplateProvider>) -> Node {
    let name = use_state(with!((editing) move || editing.map(|engine| engine.name).unwrap_or_default()));
    let url_template = use_state(with!((editing) move || editing.map(|engine| engine.url_template).unwrap_or_default()));
    let error = use_state(|| None::<Str>);
    let is_editing = editing.is_some();
    let submit = move || {
        let (name, url) = (name.get(), url_template.get());
        let (name, url) = (name.trim(), url.trim());
        if let Err(text) = check(mode, name, url) {
            return error.set(Some(text));
        }
        let (name, url) = (Str::from(name.to_owned()), Str::from(url.to_owned()));
        match &editing {
            Some(engine) => search_providers(mode).update_custom_engine(&engine.id, name, url),
            None => search_providers(mode).add_custom_engine(name, url),
        }
        modal_commands::pop();
    };
    let (title, example_path, hint, name_placeholder) = match mode {
        SearchProviderMode::Text => (
            if is_editing { tr!("Edit search engine") } else { tr!("Add search engine") },
            "/search?q=",
            tr!("Use {query} where the search text should be inserted.", query = "{query}"),
            tr!("My search engine"),
        ),
        SearchProviderMode::Image => (
            if is_editing { tr!("Edit reverse image search engine") } else { tr!("Add reverse image search engine") },
            "/searchbyimage?url=",
            tr!("Use {url} where the image URL should be inserted.", url = "{url}"),
            tr!("My reverse image search"),
        ),
        SearchProviderMode::Translate => (
            if is_editing { tr!("Edit translation provider") } else { tr!("Add translation provider") },
            "/translate?text=",
            tr!("Use {query} where the text to translate should be inserted.", query = "{query}"),
            tr!("My translator"),
        ),
    };
    let change = move |field: State<Str>| {
        move |event: AnyEvent| {
            field.set(event.value().into());
            error.set(None);
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} data-flx="user.chat-settings-tab.add-custom-search-engine-modal.modal-root">
            <modal::Header title={title} data-flx="user.chat-settings-tab.add-custom-search-engine-modal.modal-header" />
            <modal::Content data-flx="user.chat-settings-tab.add-custom-search-engine-modal.modal-content">
                <modal::ContentLayout data-flx="user.chat-settings-tab.add-custom-search-engine-modal.modal-content-layout">
                    <Input label={tr!("Name")} value={name.get()} onChange={change(name)} placeholder={name_placeholder} autoFocus={true}
                        data-flx="user.chat-settings-tab.add-custom-search-engine-modal.input.set-name" />
                    <Input label={tr!("URL pattern")} value={url_template.get()} onChange={change(url_template)}
                        placeholder={format!("{EXAMPLE_URL}{example_path}{}", mode.placeholder())} error={error.get()}
                        data-flx="user.chat-settings-tab.add-custom-search-engine-modal.input.set-url-template" />
                    <modal::Description data-flx="user.chat-settings-tab.add-custom-search-engine-modal.url-hint">{hint}</modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="user.chat-settings-tab.add-custom-search-engine-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop}
                    data-flx="user.chat-settings-tab.add-custom-search-engine-modal.button.close">{tr!("Cancel")}</Button>
                <Button variant={ButtonVariant::Primary} onClick={submit}
                    data-flx="user.chat-settings-tab.add-custom-search-engine-modal.button.submit">
                    {if is_editing { tr!("Save") } else { tr!("Add") }}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
