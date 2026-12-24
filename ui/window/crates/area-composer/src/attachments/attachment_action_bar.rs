// SPDX-License-Identifier: AGPL-3.0-or-later
// From AttachmentActionBar and AttachmentActionBarButton in
// fluxer_app/src/features/channel/components/ChannelAttachmentArea.tsx

use super::attachment_edit_modal::AttachmentEditModal;
use base::constants::channel_constants::message_attachment_flags::IS_SPOILER;
use base::tr;
use css::ChannelAttachmentArea as styles;
use icons::{EyeIcon, EyeSlashIcon, Icon, IconRef, PencilIcon, TrashIcon};
use state::messaging::composer_key::ComposerKey;
use state::messaging::upload::{cloud_upload, CloudAttachment};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[component]
pub fn AttachmentActionBarButton(label: Str, icon: IconRef, on_click: Callback<()>, danger: bool) -> Node {
    let click = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        on_click.call(());
    };
    jsx! {
        <Tooltip text={label.clone()}>
            <FocusRing offset={-2}>
                <button type="button" aria-label={label} onClick={click} className={cx![styles::button, danger.then_some(styles::danger)]}
                    data-flx="channel.channel-attachment-area.attachment-action-bar-button.button.click">
                    <Icon icon={icon} className={styles::actionBarIcon}
                        data-flx="channel.channel-attachment-area.attachment-action-bar-button.action-bar-icon" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}

#[component]
pub fn AttachmentActionBar(composer_key: ComposerKey, attachment: Rc<CloudAttachment>) -> Node {
    let id = attachment.id;
    let is_spoiler = attachment.flags & IS_SPOILER != 0;
    let toggle_spoiler = with!((composer_key) move |()| {
        cloud_upload().update_attachment(&composer_key, id, |file| {
            file.flags = if is_spoiler { file.flags & !IS_SPOILER } else { file.flags | IS_SPOILER };
            file.spoiler = !is_spoiler;
        });
    });
    let edit = with!((composer_key) move |()| {
        let (composer_key, attachment) = (composer_key.clone(), attachment.clone());
        modal_commands::push(move || {
            jsx! { <AttachmentEditModal composer_key={composer_key.clone()} attachment={attachment.clone()} /> }
        });
    });
    let remove = move |()| cloud_upload().remove_attachment(&composer_key, id);
    jsx! {
        <div className={styles::actionBarContainer} data-flx="channel.channel-attachment-area.attachment-action-bar.action-bar-container">
            <div className={styles::actionBar} role="toolbar" aria-label={tr!("Attachment actions")}
                data-flx="channel.channel-attachment-area.attachment-action-bar.action-bar">
                <AttachmentActionBarButton icon={if is_spoiler { EyeSlashIcon::ICON } else { EyeIcon::ICON }}
                    label={if is_spoiler { tr!("Remove spoiler") } else { tr!("Spoiler attachment") }}
                    on_click={Callback::<()>::new(toggle_spoiler)} />
                <AttachmentActionBarButton icon={PencilIcon::ICON} label={tr!("Edit attachment")} on_click={Callback::<()>::new(edit)} />
                <AttachmentActionBarButton icon={TrashIcon::ICON} label={tr!("Remove attachment")} danger={true}
                    on_click={Callback::<()>::new(remove)} />
            </div>
        </div>
    }
}
