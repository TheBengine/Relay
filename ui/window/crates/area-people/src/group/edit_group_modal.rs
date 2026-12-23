// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/EditGroupModal.tsx and GroupMatureContentSwitch.tsx

use super::use_edit_group_form::use_edit_group_form;
use base::{tr, Id};
use css::EditGroupModal as styles;
use icons::PlusIcon;
use state::channel::channel_utils;
use ui::commands::modal_commands;
use ui::components::form::{Form, Input, Rules, Switch};
use ui::field;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[component]
pub fn GroupMatureContentSwitch(value: bool, on_change: Callback<bool>) -> Node {
    jsx! {
        <Switch label={tr!("Mature content")} value={value} onChange={on_change}
            description={tr!("Allows media flagged as sensitive in this group. Everyone in the group must be 18 or older. Each member still sees it according to their own sensitive content settings.")} />
    }
}

#[component]
pub fn EditGroupModal(channel_id: Id) -> Node {
    let edited = use_edit_group_form(channel_id, modal_commands::pop);
    let form = edited.form;
    let nsfw = form.control(field!(nsfw), Rules::new());
    let Some(channel) = &edited.channel else { return Node::Empty };
    let placeholder = Some(channel_utils::get_dm_display_name(channel)).filter(|name| !name.is_empty()).unwrap_or(tr!("My group"));
    let has_icon = edited.icon_presentable.is_some();
    let icon_preview = match (&edited.preview_icon_url, &edited.icon_presentable) {
        (Some(url), _) => jsx! {
            <div className={styles::iconPreview} style={style! { "background-image" => format!("url({url})") }} data-flx="channel.edit-group-modal.icon-preview" />
        },
        (None, Some(url)) => jsx! {
            <div className={styles::iconPreview} style={style! { "background-image" => format!("url({url})") }} data-flx="channel.edit-group-modal.icon-preview--2" />
        },
        (None, None) => jsx! {
            <div className={styles::iconPlaceholder} data-flx="channel.edit-group-modal.icon-placeholder">
                <PlusIcon weight="regular" className={styles::iconPlaceholderIcon} data-flx="channel.edit-group-modal.icon-placeholder-icon" />
            </div>
        },
    };
    let name_rules = Rules::new().max_length(100, tr!("Group name must not exceed 100 characters"));
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="channel.edit-group-modal.modal-root">
            <Form onSubmit={edited.submit.clone()} data-flx="channel.edit-group-modal.form.submit">
                <modal::Header title={tr!("Edit group")} data-flx="channel.edit-group-modal.modal-header" />
                <modal::Content data-flx="channel.edit-group-modal.modal-content">
                    <modal::ContentLayout data-flx="channel.edit-group-modal.modal-content-layout">
                        <div className={styles::iconSection} data-flx="channel.edit-group-modal.icon-section">
                            <div className={styles::iconLabel} data-flx="channel.edit-group-modal.icon-label"><Trans>{tr!("Group icon")}</Trans></div>
                            <div className={styles::iconContainer} data-flx="channel.edit-group-modal.icon-container">
                                {icon_preview}
                                <div className={styles::iconActions} data-flx="channel.edit-group-modal.icon-actions">
                                    <div className={styles::iconButtonGroup} data-flx="channel.edit-group-modal.icon-button-group">
                                        <Button variant={ButtonVariant::Secondary} small={true} onClick={edited.open_icon_upload.clone()}
                                            data-flx="channel.edit-group-modal.button.icon-upload-click">
                                            <Trans>{if has_icon { tr!("Change icon") } else { tr!("Upload icon") }}</Trans>
                                        </Button>
                                        {has_icon.then(|| jsx! {
                                            <Button variant={ButtonVariant::Secondary} small={true} onClick={edited.clear_icon.clone()}
                                                data-flx="channel.edit-group-modal.button.clear-icon">
                                                <Trans>{tr!("Remove icon")}</Trans>
                                            </Button>
                                        })}
                                    </div>
                                </div>
                            </div>
                            {form.error("icon").filter(|error| !error.is_empty()).map(|error| jsx! {
                                <p className={styles::iconError} data-flx="channel.edit-group-modal.icon-error">{error}</p>
                            })}
                        </div>
                        <Input
                            data-flx="channel.edit-group-modal.input.text"
                            {..form.register(field!(name), name_rules)}
                            type="text"
                            label={tr!("Group name")}
                            placeholder={placeholder}
                            maxLength={100}
                            error={form.error("name")}
                        />
                        {edited.is_owner.then(|| jsx! { <GroupMatureContentSwitch value={nsfw.value} onChange={nsfw.on_change.clone()} /> })}
                    </modal::ContentLayout>
                </modal::Content>
                <modal::Footer data-flx="channel.edit-group-modal.modal-footer">
                    <Button type="submit" submitting={form.is_submitting()} data-flx="channel.edit-group-modal.button.submit">
                        <Trans>{tr!("Save")}</Trans>
                    </Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}

pub fn open_edit_group(channel_id: Id) {
    modal_commands::push(move || jsx! { <EditGroupModal channelId={channel_id} /> });
}
