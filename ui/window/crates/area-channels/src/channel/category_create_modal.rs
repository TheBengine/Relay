// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/CategoryCreateModal.tsx

use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::ChannelCreateModal as styles;
use serde_json::json;
use shared::form_errors::form_submit;
use state::channel::channel_commands;
use state::guilds;
use ui::commands::modal_commands;
use ui::components::form::{use_form, Form, Input, Rules};
use ui::dialogs::{modal, ModalSize};
use ui::{field, Button, ButtonVariant};
use view::prelude::*;

#[derive(Clone, PartialEq, Default)]
struct FormInputs {
    name: String,
}

#[component]
fn CategoryCreateModal(guild: Id) -> Node {
    let form = use_form(FormInputs::default);
    let community_is_18 = guilds().get_guild(guild).is_some_and(|guild| guild.nsfw);
    let submit = form_submit(form, "name", &["name"], move |data: FormInputs| async move {
        let asked = json!({
            "name": data.name, "url": null, "type": channel_types::GUILD_CATEGORY, "parent_id": null, "bitrate": null, "user_limit": null,
        });
        channel_commands::create(guild, &asked).await?;
        modal_commands::pop();
        Ok(())
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="channel.category-create-modal.modal-root">
            <Form onSubmit={submit} data-flx="channel.category-create-modal.form.submit">
                <modal::Header title={tr!("Create category")} data-flx="channel.category-create-modal.modal-header" />
                <modal::Content data-flx="channel.category-create-modal.modal-content">
                    <modal::ContentLayout data-flx="channel.category-create-modal.modal-content-layout">
                        <Input data-flx="channel.category-create-modal.input" {..form.register(field!(name), Rules::new())} autoComplete="off"
                            autoFocus={true} error={form.error("name")} label={tr!("Name")} maxLength={100} minLength={1}
                            placeholder={tr!("New category")} required={true} />
                        {community_is_18.then(|| jsx! {
                            <p className={styles::ageNote} data-flx="channel.category-create-modal.age-note">
                                {tr!("This category will be 18+, same as the community. You can change this in the category settings.")}
                            </p>
                        })}
                    </modal::ContentLayout>
                </modal::Content>
                <modal::Footer data-flx="channel.category-create-modal.modal-footer">
                    <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="channel.category-create-modal.button.pop">
                        {tr!("Cancel")}
                    </Button>
                    <Button type="submit" submitting={form.is_submitting()} data-flx="channel.category-create-modal.button.submit">
                        {tr!("Create category")}
                    </Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}

pub fn open(guild: Id) {
    modal_commands::push(move || jsx! { <CategoryCreateModal guild={guild} /> });
}
