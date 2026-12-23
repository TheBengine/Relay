// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/ThemeDetailsModal.tsx

use base::{texts, tr};
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use ui_base::theme::{theme_library, upsert_theme_css_header, ThemeMetadata};
use view::prelude::*;

/// Of "one, two".
fn parse_tag_input(value: &str) -> Vec<Str> {
    value.split(',').map(str::trim).filter(|tag| !tag.is_empty()).map(|tag| tag.to_owned().into()).collect()
}

#[component]
pub fn ThemeDetailsModal(theme_id: Str) -> Node {
    let theme = theme_library().theme(&theme_id);
    let details = use_state(|| {
        let theme = theme.as_deref().cloned();
        theme.map(|theme| [theme.name, theme.author, theme.version, theme.tags.join(", ").into(), theme.description]).unwrap_or_default()
    });
    let saving = use_state(|| false);
    let Some(theme) = theme else { return Node::Empty };
    let label = theme.label().clone();
    let save = move || {
        let [name, author, version, tags, description] = details.get();
        let name = Some(name.trim()).filter(|name| !name.is_empty()).map_or(theme.name.clone(), |name| name.to_owned().into());
        let metadata = ThemeMetadata { name, description, author, version, tags: parse_tag_input(&tags) };
        let css: Str = upsert_theme_css_header(&theme.css, &metadata).into();
        let id = theme.id.clone();
        saving.set(true);
        view::spawn(async move {
            let change = |theme: &mut ui_base::theme::ThemeLibraryTheme| {
                let ThemeMetadata { name, description, author, version, tags } = metadata;
                (theme.name, theme.description, theme.author) = (name, description, author);
                (theme.version, theme.tags, theme.css) = (version, tags, css);
            };
            theme_library().update_theme_details(&id, change).await;
            toast_commands::success(tr!("Theme saved."));
            modal_commands::pop();
            saving.set(false);
        });
    };
    let field = |at: usize, label: Str, name: &str, placeholder: Option<Str>| {
        let change = move |event: AnyEvent| details.update(|details| details[at] = event.value().into());
        let value = details.with(|details| details[at].clone());
        jsx! {
            <Input label={label} value={value} placeholder={placeholder} onChange={change}
                data-flx={format!("theme-settings.theme-details-modal.input.set-{name}")} />
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="theme-settings.theme-details-modal.modal-root">
            <modal::Header title={tr!("Edit {themeName}", themeName = label)} data-flx="theme-settings.theme-details-modal.modal-header" />
            <modal::Content data-flx="theme-settings.theme-details-modal.modal-content">
                <modal::ContentLayout data-flx="theme-settings.theme-details-modal.modal-content-layout">
                    <modal::InputGroup data-flx="theme-settings.theme-details-modal.modal-input-group">
                        {field(0, tr!("Name"), "name", None)}
                        {field(1, tr!("Author"), "author", None)}
                        {field(2, tr!("Version"), "version", None)}
                        {field(3, tr!("Tags"), "tags", Some(tr!("comma, separated")))}
                        {field(4, texts::DESCRIPTION.into(), "description", None)}
                    </modal::InputGroup>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="theme-settings.theme-details-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop} data-flx="theme-settings.theme-details-modal.button.pop">
                    {texts::CANCEL}
                </Button>
                <Button onClick={save} submitting={saving.get()} data-flx="theme-settings.theme-details-modal.button.save">{crate::said("Save")}</Button>
            </modal::Footer>
        </modal::Root>
    }
}
