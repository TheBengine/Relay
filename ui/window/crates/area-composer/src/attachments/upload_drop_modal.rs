// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/UploadDropModal.tsx

use base::tr;
use css::UploadDropModal as styles;
use icons::{ArrowFatUpIcon, FileIcon};
use state::channel::channel_utils::get_dm_display_name;
use state::Channel;
use std::rc::Rc;
use view::prelude::*;

/// Stands over the window while files are held over it.
#[component]
pub fn UploadDropModal(channel: Rc<Channel>, is_shift_held: bool, is_slowmode_active: bool) -> Node {
    let name: Str = match &channel.name {
        _ if channel.is_private() => get_dm_display_name(&channel),
        Some(name) if !name.is_empty() => format!("#{name}").into(),
        _ => tr!("Unknown channel"),
    };
    let title = if is_shift_held {
        tr!("Upload directly to {displayName}", displayName = &name)
    } else {
        tr!("Upload to {displayName}", displayName = &name)
    };
    let description = match (is_shift_held, is_slowmode_active) {
        (true, _) => tr!("Files will be sent immediately without preview."),
        (_, true) => tr!("You can add comments before uploading. Direct upload is disabled during slowmode."),
        _ => tr!("You can add comments before uploading. Hold Shift to upload directly."),
    };
    jsx! {
        <div className={styles::overlay} data-flx="messaging.upload-drop-modal.overlay">
            <div className={styles::dialog} data-flx="messaging.upload-drop-modal.dialog">
                <div className={styles::dialogIconCircle} data-flx="messaging.upload-drop-modal.dialog-icon-circle">
                    <FileIcon className={styles::dialogIcon} weight="fill" data-flx="messaging.upload-drop-modal.dialog-icon" />
                </div>
                <div className={styles::dialogTextBlock} data-flx="messaging.upload-drop-modal.dialog-text-block">
                    <h2 className={styles::dialogTitle} data-flx="messaging.upload-drop-modal.dialog-title">{title}</h2>
                    <p className={styles::dialogDescription} data-flx="messaging.upload-drop-modal.dialog-description">{description}</p>
                </div>
                <div className={cx![styles::statusBanner, if is_shift_held { styles::statusBannerActive } else { styles::statusBannerDefault }]}
                    data-flx="messaging.upload-drop-modal.status-banner">
                    <div className={cx![styles::statusIndicator, is_shift_held.then_some(styles::statusIndicatorActive)]}
                        data-flx="messaging.upload-drop-modal.status-indicator">
                        <ArrowFatUpIcon className={styles::statusIcon} weight="fill" data-flx="messaging.upload-drop-modal.status-icon" />
                    </div>
                    <span data-flx="messaging.upload-drop-modal.span">
                        {if is_shift_held { tr!("Direct upload active") } else { tr!("Hold for instant upload") }}
                    </span>
                </div>
            </div>
        </div>
    }
}
