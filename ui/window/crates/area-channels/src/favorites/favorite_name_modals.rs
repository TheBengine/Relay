// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/CreateFavoriteCategoryModal.tsx
// and features/channel/components/modals/RenameChannelModal.tsx

use base::tr;
use shared::form_errors::form_submit;
use state::messaging::favorites::favorites;
use ui::commands::modal_commands;
use ui::components::form::{use_form, Form, Input, Rules};
use ui::dialogs::{modal, ModalSize};
use ui::{field, Button, ButtonVariant};
use ui_base::hooks::use_cursor_at_end;
use view::prelude::*;

#[derive(Clone, PartialEq, Default)]
struct FormInputs {
    name: String,
}

#[component]
fn CreateFavoriteCategoryModal() -> Node {
    let form = use_form(FormInputs::default);
    let submit = form_submit(form, "name", &["name"], move |data: FormInputs| async move {
        favorites().create_category(data.name.into());
        modal_commands::pop();
        Ok(())
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="expressions.create-favorite-category-modal.modal-root">
            <Form onSubmit={submit} aria-label={tr!("Create favourite category form")}
                data-flx="expressions.create-favorite-category-modal.form.submit">
                <modal::Header title={tr!("Create category")} data-flx="expressions.create-favorite-category-modal.modal-header" />
                <modal::Content data-flx="expressions.create-favorite-category-modal.modal-content">
                    <modal::ContentLayout data-flx="expressions.create-favorite-category-modal.modal-content-layout">
                        <Input data-flx="expressions.create-favorite-category-modal.input" {..form.register(field!(name), Rules::new())}
                            autoComplete="off" autoFocus={true} error={form.error("name")} label={tr!("Category name")} maxLength={100}
                            minLength={1} placeholder={tr!("New category")} required={true} />
                    </modal::ContentLayout>
                </modal::Content>
                <modal::Footer data-flx="expressions.create-favorite-category-modal.modal-footer">
                    <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary}
                        data-flx="expressions.create-favorite-category-modal.button.pop">{tr!("Cancel")}</Button>
                    <Button type="submit" submitting={form.is_submitting()} data-flx="expressions.create-favorite-category-modal.button.submit">
                        {tr!("Create category")}
                    </Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}

pub fn open_create_category() {
    modal_commands::push(|| jsx! { <CreateFavoriteCategoryModal /> });
}

#[component]
fn RenameChannelModal(current_name: Str, on_save: Callback<Str>) -> Node {
    let form = use_form(|| FormInputs { name: current_name.to_string() });
    let at_end = use_cursor_at_end();
    let submit = form_submit(form, "name", &["name"], move |data: FormInputs| {
        on_save.call(data.name.into());
        modal_commands::pop();
        async { Ok(()) }
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="channel.rename-channel-modal.modal-root">
            <Form onSubmit={submit} aria-label={tr!("Rename channel form")} data-flx="channel.rename-channel-modal.form.submit">
                <modal::Header title={tr!("Change nickname")} data-flx="channel.rename-channel-modal.modal-header" />
                <modal::Content data-flx="channel.rename-channel-modal.modal-content">
                    <modal::ContentLayout data-flx="channel.rename-channel-modal.modal-content-layout">
                        <Input data-flx="channel.rename-channel-modal.input" {..form.register(field!(name), Rules::new())} ref={at_end}
                            autoFocus={true} autoComplete="off" error={form.error("name")} label={tr!("Nickname")} maxLength={100}
                            placeholder={tr!("Channel nickname")} />
                    </modal::ContentLayout>
                </modal::Content>
                <modal::Footer data-flx="channel.rename-channel-modal.modal-footer">
                    <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="channel.rename-channel-modal.button.pop">
                        {tr!("Cancel")}
                    </Button>
                    <Button type="submit" submitting={form.is_submitting()} data-flx="channel.rename-channel-modal.button.submit">{tr!("Save")}</Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}

/// A name of one's own for a favourite channel or category.
pub fn open_rename(current_name: Str, on_save: impl Fn(Str) + 'static) {
    let on_save = Callback::new(on_save);
    modal_commands::push(move || jsx! { <RenameChannelModal currentName={&current_name} onSave={&on_save} /> });
}
