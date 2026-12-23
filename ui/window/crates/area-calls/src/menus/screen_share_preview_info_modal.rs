// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/modals/ScreenSharePickerModal.tsx, ScreenSharePreviewInfoModal

use crate::engine::connection::connection;
use base::tr;
use css::ScreenSharePickerModal as styles;
use ::state::{channels, privacy_preferences, runtime_config};
use ui::commands::modal_commands::{self, modal};
use ui::components::form::Switch;
use ui::dialogs::{modal, ModalSize};
use view::prelude::*;

#[component]
fn ScreenSharePreviewInfoModal() -> Node {
    let channel = connection().channel().and_then(|id| channels().get_channel(id));
    let name = runtime_config().product_name();
    let (info, privacy) = match channel {
        Some(channel) if channel.is_dm() => (
            tr!("When previews are enabled, {productName} uploads occasional JPEG frames from your screen share so the other person in this DM can see a thumbnail before they watch.", productName = name.clone()),
            tr!("Preview images are stored by {productName} temporarily for delivery and are not end-to-end encrypted. Disable previews if you do not want screen-share frames uploaded for thumbnails.", productName = name),
        ),
        Some(channel) if channel.is_group_dm() => (
            tr!("When previews are enabled, {productName} uploads occasional JPEG frames from your screen share so other people in this group DM can see a thumbnail before they watch.", productName = name.clone()),
            tr!("Preview images are stored by {productName} temporarily for delivery and are not end-to-end encrypted. People in this group DM do not need to be actively watching your stream to see the thumbnail.", productName = name),
        ),
        _ => (
            tr!("When previews are enabled, {productName} uploads occasional JPEG frames from your screen share so people with permission to connect to this voice channel can see a thumbnail before they watch.", productName = name.clone()),
            tr!("Preview images are stored by {productName} temporarily for delivery and are not end-to-end encrypted. People still need permission to connect, but they do not need to be actively watching your stream.", productName = name),
        ),
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="voice.screen-share-picker-modal.preview-info-modal.root">
            <modal::Header title={tr!("Screen share previews")} data-flx="voice.screen-share-picker-modal.preview-info-modal.header" />
            <modal::Content data-flx="voice.screen-share-picker-modal.preview-info-modal.content">
                <modal::ContentLayout className={styles::previewInfoContent} data-flx="voice.screen-share-picker-modal.preview-info-modal.content-layout">
                    <modal::Description data-flx="voice.screen-share-picker-modal.preview-info-modal.description">{info}</modal::Description>
                    <p className={styles::previewInfoParagraph} data-flx="voice.screen-share-picker-modal.preview-info-modal.e2ee">{privacy}</p>
                    <p className={styles::previewInfoParagraph} data-flx="voice.screen-share-picker-modal.preview-info-modal.disable">
                        {tr!("Disabling previews stops future preview uploads. Existing preview images may remain visible until the stream ends or the preview refreshes.")}
                    </p>
                    <Switch className={styles::previewInfoSwitch} label={tr!("Screen share previews")}
                        description={tr!("Upload preview frames for screen shares.")}
                        value={!privacy_preferences().get_disable_stream_previews()}
                        onChange={|on: bool| privacy_preferences().set_disable_stream_previews(!on)} />
                </modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}

pub fn open_screen_share_preview_privacy_modal() {
    modal_commands::push(modal(|| jsx! { <ScreenSharePreviewInfoModal /> }));
}
