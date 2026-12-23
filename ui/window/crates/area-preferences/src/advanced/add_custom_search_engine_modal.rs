// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/chat_settings_tab/AddCustomSearchEngineModal.tsx

use base::{texts, tr};
use state::search::url_template_providers::{search_providers, SearchProviderMode, UrlTemplateProvider};
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

struct Words {
    add: &'static str,
    edit: &'static str,
    example_path: &'static str,
    inserted: &'static str,
    name: &'static str,
}

fn words(kind: SearchProviderMode) -> Words {
    match kind {
        SearchProviderMode::Text => Words {
            add: "Add search engine",
            edit: "Edit search engine",
            example_path: "/search?q=",
            inserted: "search text",
            name: "My search engine",
        },
        SearchProviderMode::Image => Words {
            add: "Add reverse image search engine",
            edit: "Edit reverse image search engine",
            example_path: "/searchbyimage?url=",
            inserted: "image URL",
            name: "My reverse image search",
        },
        SearchProviderMode::Translate => Words {
            add: "Add translation provider",
            edit: "Edit translation provider",
            example_path: "/translate?text=",
            inserted: "text to translate",
            name: "My translator",
        },
    }
}

/// What is wrong with it; empty when nothing is.
fn problem(kind: SearchProviderMode, name: &str, url: &str, is_url: impl Fn(&str) -> bool) -> Str {
    let placeholder = kind.placeholder();
    if name.is_empty() {
        tr!("Name is required.")
    } else if url.is_empty() {
        tr!("URL pattern is required.")
    } else if !url.contains(placeholder) {
        tr!("URL pattern must contain the {placeholder} placeholder.", placeholder = placeholder)
    } else if !is_url(&url.replacen(placeholder, "test", 1)) {
        tr!("URL pattern must be a valid URL.")
    } else {
        Str::default()
    }
}

#[component]
pub fn AddCustomSearchEngineModal(kind: SearchProviderMode, editing: Option<UrlTemplateProvider>) -> Node {
    let name = use_state(|| editing.as_ref().map(|engine| engine.name.clone()).unwrap_or_default());
    let url_template = use_state(|| editing.as_ref().map(|engine| engine.url_template.clone()).unwrap_or_default());
    let error = use_state(Str::default);
    let words = words(kind);
    let is_editing = editing.is_some();
    let submit = move || {
        let (name, url) = (name.get(), url_template.get());
        let (name, url) = (name.trim(), url.trim());
        let problem = problem(kind, name, url, |url| web::Url::new(url).is_ok());
        if !problem.is_empty() {
            return error.set(problem);
        }
        let (store, name, url) = (search_providers(kind), name.to_owned().into(), url.to_owned().into());
        match &editing {
            Some(engine) => store.update_custom_engine(&engine.id, name, url),
            None => store.add_custom_engine(name, url),
        }
        modal_commands::pop();
    };
    let change = move |field: State<Str>| move |event: AnyEvent| {
        field.set(event.value().into());
        error.set(Str::default());
    };
    let flx = |part: &str| format!("user.chat-settings-tab.add-custom-search-engine-modal.{part}");
    let example = format!("https://example.com{}{}", words.example_path, kind.placeholder());
    let hint = format!("Use {} where the {} should be inserted.", kind.placeholder(), words.inserted);
    jsx! {
        <modal::Root size={ModalSize::Small} onClose={modal_commands::pop} data-flx={flx("modal-root")}>
            <modal::Header title={if is_editing { words.edit } else { words.add }} onClose={modal_commands::pop} data-flx={flx("modal-header")} />
            <modal::Content data-flx={flx("modal-content")}>
                <modal::ContentLayout data-flx={flx("modal-content-layout")}>
                    <Input label={tr!("Name")} value={name.get()} onChange={change(name)} placeholder={words.name} autoFocus data-flx={flx("input.set-name")} />
                    <Input label={tr!("URL pattern")} value={url_template.get()} onChange={change(url_template)} placeholder={example}
                        error={error.get()} data-flx={flx("input.set-url-template")} />
                    <modal::Description data-flx={flx("url-hint")}>{hint}</modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx={flx("modal-footer")}>
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop} data-flx={flx("button.close")}>{texts::CANCEL}</Button>
                <Button onClick={submit} data-flx={flx("button.submit")}>{if is_editing { texts::SAVE } else { "Add" }}</Button>
            </modal::Footer>
        </modal::Root>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_needs_the_placeholder() {
        let is_url = |url: &str| url.starts_with("https://");
        let of = |name, url| problem(SearchProviderMode::Text, name, url, is_url);
        assert_eq!(of("", ""), "Name is required.");
        assert_eq!(of("a", ""), "URL pattern is required.");
        assert_eq!(of("a", "https://a/{url}"), "URL pattern must contain the {query} placeholder.");
        assert_eq!(of("a", "{query}"), "URL pattern must be a valid URL.");
        assert_eq!(of("a", "https://a/{query}"), "");
    }
}
