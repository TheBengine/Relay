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
    state::slots::OPEN_POST_MEDIA.fill(|state::slots::PostMedia { post, message, attachments, first }| {
        let items = messaging::media_viewer_item_utils::attachments_to_viewer_items(&attachments);
        let at = messaging::media_viewer_item_utils::find_viewer_item_index(&items, Some(first));
        let source = media::media_viewer::MediaViewerSource {
            message: Some(message),
            source_channel: Some(post.clone()),
            source_post: Some(post),
        };
        media::media_viewer::media_viewer().open(items, at, source);
    });
    state::slots::FULL_VIEW_LABEL.fill(|attachment| {
        use messaging::media_viewer_item_utils::MediaKind;
        if !attachments::attachment_utils::is_media_attachment(&attachment) {
            return None;
        }
        Some(match messaging::media_viewer_item_utils::determine_media_type(&attachment) {
            MediaKind::Video => base::tr!("Open video in full view"),
            MediaKind::Gifv => base::tr!("Open animated GIF video in full view"),
            MediaKind::Gif => base::tr!("Open animated GIF in full view"),
            _ => base::tr!("Open image in full view"),
        })
    });
    state::slots::SENSITIVE_MEDIA_HIDDEN
        .fill(|channel_id| media::use_mature_media::is_sensitive_media_hidden(false, Some(channel_id)));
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
