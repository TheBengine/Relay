// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/AddFavoriteMemeModal.tsx, EditFavoriteMemeModal.tsx
// and meme_form/MemeFormFields.tsx


use base::constants::limit_constants::MAX_FAVORITE_MEME_TAGS;
use base::wire::Field;
use base::{tr, Id};
use css::EditFavoriteMemeModal as styles;
use shared::expressions::tag_list_field::TagListField;
use state::expressions::favorite_meme::FavoriteMeme;
use state::expressions::favorite_meme_commands::*;
use state::users;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::form::{use_form, use_form_submit, Form, FormHandle, Input, Rules, Textarea};
use ui::dialogs::{modal, ModalSize};
use ui::i18n::Trans;
use ui::{field, Button, ButtonVariant};
use view::prelude::*;

const FIELDS: &[&str] = &["name", "alt_text", "tags"];

#[derive(Clone, PartialEq)]
struct FormInputs {
    name: String,
    alt_text: String,
    tags: Vec<Str>,
}

#[component]
fn MemeFormFields(form: FormHandle<FormInputs>) -> Node {
    let user = users().current_user();
    let fallback = f64::from(MAX_FAVORITE_MEME_TAGS);
    let tag_limit = user.map_or(fallback, |user| user.limit("max_favorite_meme_tags", fallback));
    let name =
        Rules::new().required(tr!("Name is required")).max_length(100, tr!("Name must be 100 characters or fewer"));
    let alt_text = Rules::new().max_length(500, tr!("Alt text must be 500 characters or fewer"));
    let tags = form.control(field!(tags), Rules::new());
    jsx! {
        <>
            <Input data-flx="expressions.meme-form.meme-form-fields.input.text" {..form.register(field!(name), name)}
                autoFocus={true} type="text" label={tr!("Name")} placeholder={tr!("My awesome media")} maxLength={100}
                error={form.error("name")} required={true} />
            <Textarea data-flx="expressions.meme-form.meme-form-fields.textarea"
                {..form.register(field!(alt_text), alt_text)} name="altText" label={tr!("Alt text")} placeholder={tr!("Describe the media")}
                maxLength={500} minRows={3.0} maxRows={6.0} error={form.error("alt_text")} />
            <TagListField tags={tags.value} onChange={tags.on_change} limit={tag_limit as usize} />
        </>
    }
}

fn trimmed(text: &str) -> Option<Str> {
    Some(text.trim()).filter(|text| !text.is_empty()).map(|text| text.to_owned().into())
}

/// What is said about a new one, and where it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewFavoriteMeme {
    pub channel_id: Id,
    pub message_id: Id,
    pub attachment_id: Option<Id>,
    pub embed_index: Option<usize>,
    pub default_name: Str,
    pub default_alt_text: Str,
}

#[component]
fn AddFavoriteMemeModal(meme: NewFavoriteMeme) -> Node {
    let form = use_form(|| FormInputs {
        name: meme.default_name.to_string(),
        alt_text: meme.default_alt_text.to_string(),
        tags: Vec::new(),
    });
    let save = use_form_submit(form, FIELDS, "name", move |data: FormInputs| {
        let NewFavoriteMeme { channel_id, message_id, attachment_id, embed_index, .. } = meme;
        async move {
            let params = FavoriteMemeFromMessage {
                attachment_id,
                embed_index,
                name: data.name.trim().to_owned().into(),
                alt_text: trimmed(&data.alt_text),
                tags: Some(data.tags).filter(|tags| !tags.is_empty()),
            };
            create_favorite_meme(channel_id, message_id, &params).await?;
            modal_commands::pop_by_type::<AddFavoriteMemeModal>();
            Ok(())
        }
    });
    let cannot_save = form.watch(field!(name)).trim().is_empty() || form.is_submitting();
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true}
            data-flx="expressions.add-favorite-meme-modal.add-favorite-meme-modal-content.modal-root">
            <modal::Header title={tr!("Add to saved media")}
                data-flx="expressions.add-favorite-meme-modal.add-favorite-meme-modal-content.modal-header" />
            <modal::Content data-flx="expressions.add-favorite-meme-modal.add-favorite-meme-modal-content.modal-content">
                <Form onSubmit={save.clone()}
                    data-flx="expressions.add-favorite-meme-modal.add-favorite-meme-modal-content.form.save">
                    <modal::ContentLayout
                        data-flx="expressions.add-favorite-meme-modal.add-favorite-meme-modal-content.modal-content-layout">
                        <MemeFormFields form={form} />
                    </modal::ContentLayout>
                </Form>
            </modal::Content>
            <modal::Footer data-flx="expressions.add-favorite-meme-modal.add-favorite-meme-modal-content.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop}
                    data-flx="expressions.add-favorite-meme-modal.add-favorite-meme-modal-content.button.pop">
                    <Trans>{tr!("Cancel")}</Trans>
                </Button>
                <Button onClick={save} disabled={cannot_save}
                    data-flx="expressions.add-favorite-meme-modal.add-favorite-meme-modal-content.button.save">
                    <Trans>{tr!("Save")}</Trans>
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}

#[component]
fn EditFavoriteMemeModal(meme: Rc<FavoriteMeme>) -> Node {
    let old = FormInputs {
        name: meme.name.to_string(),
        alt_text: meme.alt_text.cloned().unwrap_or_default().to_string(),
        tags: meme.tags.to_vec(),
    };
    let form = use_form(|| old.clone());
    let id = meme.id;
    let save = use_form_submit(form, FIELDS, "name", move |data: FormInputs| {
        let params = FavoriteMemeUpdate {
            name: (data.name != old.name).then(|| data.name.trim().to_owned().into()),
            alt_text: match trimmed(&data.alt_text) {
                _ if data.alt_text == old.alt_text => Field::Absent,
                None => Field::Null,
                Some(text) => Field::Is(text),
            },
            tags: (data.tags != old.tags).then_some(data.tags),
        };
        async move {
            update_favorite_meme(id, &params).await?;
            modal_commands::pop();
            Ok(())
        }
    });
    let cannot_save = form.watch(field!(name)).trim().is_empty() || form.is_submitting();
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="expressions.edit-favorite-meme-modal.modal-root">
            <modal::Header title={tr!("Edit saved media")} data-flx="expressions.edit-favorite-meme-modal.modal-header" />
            <modal::Content data-flx="expressions.edit-favorite-meme-modal.modal-content">
                <Form onSubmit={save.clone()} aria-label={tr!("Edit saved media form")}
                    data-flx="expressions.edit-favorite-meme-modal.form.save">
                    <div className={styles::formContainer} data-flx="expressions.edit-favorite-meme-modal.form-container">
                        <MemeFormFields form={form} />
                    </div>
                </Form>
            </modal::Content>
            <modal::Footer data-flx="expressions.edit-favorite-meme-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop}
                    data-flx="expressions.edit-favorite-meme-modal.button.pop"><Trans>{tr!("Cancel")}</Trans></Button>
                <Button onClick={save} disabled={cannot_save}
                    data-flx="expressions.edit-favorite-meme-modal.button.save"><Trans>{tr!("Save")}</Trans></Button>
            </modal::Footer>
        </modal::Root>
    }
}

pub fn open_add_favorite_meme_modal(meme: NewFavoriteMeme) {
    modal_commands::push(modal_commands::modal(move || jsx! { <AddFavoriteMemeModal meme={meme.clone()} /> }));
}

pub fn open_edit_favorite_meme_modal(meme: Rc<FavoriteMeme>) {
    modal_commands::push(modal_commands::modal(move || jsx! { <EditFavoriteMemeModal meme={meme.clone()} /> }));
}
