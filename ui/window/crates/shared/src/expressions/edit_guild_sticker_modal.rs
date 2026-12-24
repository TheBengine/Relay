// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/EditGuildStickerModal.tsx

use super::sticker_form::{StickerFormFields, StickerInputs, StickerPreview, STICKER_FIELDS};
use crate::use_sticker_animation::use_sticker_animation;
use base::tr;
use css::EditGuildStickerModal as styles;
use state::expressions::guild_sticker::GuildSticker;
use state::expressions::guild_sticker_commands::{self, StickerUpdateRequest};
use state::relay::relay_guild_admin::relay_kind;
use state::user::avatar_utils::get_sticker_url;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::form::{use_form, use_form_submit, Form};
use ui::dialogs::{modal, ModalSize};
use ui::i18n::Trans;
use ui::{field, Button, ButtonVariant};
use view::prelude::*;

/// Of the community `sticker.guild_id`.
#[component]
pub fn EditGuildStickerModal(sticker: Rc<GuildSticker>, on_update: Callback) -> Node {
    let (should_animate, _) = use_sticker_animation(true, None, sticker.animated);
    let form = use_form(|| StickerInputs {
        name: sticker.name.to_string(),
        description: sticker.description.to_string(),
        tags: sticker.tags.to_vec(),
    });
    let (guild, id) = (sticker.guild_id, sticker.id);
    let save = use_form_submit(form, STICKER_FIELDS, "name", move |data: StickerInputs| {
        let on_update = on_update.clone();
        let data = StickerUpdateRequest {
            name: Some(data.name.trim().to_owned().into()),
            description: Some(data.description.trim().to_owned().into()),
            tags: Some(data.tags),
        };
        async move {
            guild_sticker_commands::update(guild, id, &data).await?;
            on_update.run();
            modal_commands::pop();
            Ok(())
        }
    });
    let cannot_save = form.watch(field!(name)).trim().is_empty() || form.is_submitting();
    let url = get_sticker_url(id, should_animate, Some(sticker.animated), Some(320));
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="expressions.edit-guild-sticker-modal.modal-root">
            <modal::Header title={tr!("Edit sticker")} data-flx="expressions.edit-guild-sticker-modal.modal-header" />
            <modal::Content data-flx="expressions.edit-guild-sticker-modal.modal-content">
                <Form onSubmit={save.clone()} data-flx="expressions.edit-guild-sticker-modal.form.save">
                    <div className={styles::content} data-flx="expressions.edit-guild-sticker-modal.content">
                        <StickerPreview imageUrl={url} altText={sticker.name.clone()} />
                        <StickerFormFields form={form} nameOnly={relay_kind(guild).is_some()} />
                    </div>
                </Form>
            </modal::Content>
            <modal::Footer data-flx="expressions.edit-guild-sticker-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop}
                    data-flx="expressions.edit-guild-sticker-modal.button.pop"><Trans>{tr!("Cancel")}</Trans></Button>
                <Button onClick={save} disabled={cannot_save}
                    data-flx="expressions.edit-guild-sticker-modal.button.save"><Trans>{tr!("Save")}</Trans></Button>
            </modal::Footer>
        </modal::Root>
    }
}
