// SPDX-License-Identifier: AGPL-3.0-or-later

//! P5: attachments, embeds, players and media viewer.

pub mod attachments;
pub mod embeds;
pub mod media;
pub mod message;
pub mod messaging;
pub mod place;
pub mod player;
pub mod viewer;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    state::slots::MESSAGE_ATTACHMENTS.fill(message::message_attachments::message_attachments);
    state::slots::MESSAGE_POLL.fill(|message| match &message.poll {
        Some(poll) => view::jsx! { <embeds::poll::Poll message={message.clone()} poll={poll.clone()} /> },
        None => view::Node::Empty,
    });
    state::slots::MEDIA_VIEWER.fill(|()| view::jsx! { <viewer::media_viewer_modal::MediaViewerModal /> });
    state::slots::MEDIA_VIEWER_IS_OPEN.fill(|()| rx::untracked(|| media::media_viewer::media_viewer().is_open()));
    state::slots::SAVE_FILE.fill(|file: state::slots::SaveFile| {
        let kind = messaging::media_viewer_item_utils::MediaKind::File;
        messaging::file_download_utils::download(file.src, kind, Some(file.name));
    });
    state::slots::SHOW_LOCAL_PICTURE.fill(|state::slots::LocalMedia { src, width, height, filename }| {
        let item = messaging::media_viewer_item_utils::MediaViewerItem {
            original_src: src.clone(),
            src,
            natural_width: width,
            natural_height: height,
            filename: Some(filename),
            ..Default::default()
        };
        media::media_viewer::media_viewer().open(vec![item], 0, Default::default());
    });
    state::slots::LOCAL_VIDEO.fill(|state::slots::LocalMedia { src, width, height, .. }| {
        let natural = Some(ui::utils::dimension_utils::MediaDimensions { width, height });
        view::jsx! { <media::embed_video::EmbedVideo embed_url={src.clone()} src={src} natural={natural} place={place::MediaPlace::default()} /> }
    });
}

/// Reads what the last visit left behind. Runs once, after `register`.
pub fn start() {
    player::video_volume::start();
}
