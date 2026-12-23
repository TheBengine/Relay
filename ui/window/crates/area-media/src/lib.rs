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
}

/// Reads what the last visit left behind. Runs once, after `register`.
pub fn start() {
    player::video_volume::start();
}
