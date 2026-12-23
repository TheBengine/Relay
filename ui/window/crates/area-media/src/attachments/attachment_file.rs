// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/AttachmentFile.tsx

use super::attachment_utils::ATTACHMENT_CARD_WIDTH;
use crate::media::media_menu::{open_media_menu, MediaMenu};
use crate::messaging::attachment_preview_utils::{extension_of, should_preview_attachment};
use crate::messaging::file_download_utils::download;
use crate::messaging::media_dimension_config::format_file_size;
use crate::messaging::media_viewer_item_utils::{proxy_url_of, url_of, MediaKind};
use crate::messaging::names::split_filename;
use crate::place::{MediaPlace, MESSAGE_MEDIA};
use base::tr;
use base::wire::Attachment;
use css::AttachmentFile as styles;
use icons::{
    DownloadSimpleIcon, FileArchiveIcon, FileAudioIcon, FileCodeIcon, FileIcon, FileImageIcon, FilePdfIcon, FilePptIcon,
    FileTextIcon, FileVideoIcon, FileXlsIcon, Weight,
};
use ui::theme::rem_from_px;
use view::prelude::*;

fn file_type_icon(extension: &str) -> Node {
    macro_rules! icon {
        ($icon:ident, $flx:literal) => {
            jsx! {
                <$icon size={rem_from_px(32.0)} data-flx={concat!("channel.embeds.attachments.attachment-file.get-file-type-icon.", $flx)} />
            }
        };
    }
    match extension {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "bmp" | "ico" => icon!(FileImageIcon, "file-image-icon"),
        "pdf" => icon!(FilePdfIcon, "file-pdf-icon"),
        "txt" | "rtf" | "md" | "log" => icon!(FileTextIcon, "file-text-icon"),
        "doc" | "docx" => icon!(FileTextIcon, "file-text-icon--2"),
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => icon!(FileArchiveIcon, "file-archive-icon"),
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "wma" => icon!(FileAudioIcon, "file-audio-icon"),
        "mp4" | "webm" | "mov" | "avi" | "mkv" | "flv" | "wmv" => icon!(FileVideoIcon, "file-video-icon"),
        "js" | "jsx" | "ts" | "tsx" | "py" | "java" | "c" | "cpp" | "h" | "css" | "html" | "json" | "xml" | "yml" | "yaml"
        | "sh" | "go" | "rs" | "rb" | "php" => icon!(FileCodeIcon, "file-code-icon"),
        "xls" | "xlsx" | "csv" => icon!(FileXlsIcon, "file-xls-icon"),
        "ppt" | "pptx" => icon!(FilePptIcon, "file-ppt-icon"),
        _ => icon!(FileIcon, "file-icon"),
    }
}

/// `place`: of the message; the file itself is filled in here.
#[component]
pub fn AttachmentFile(attachment: Attachment, place: MediaPlace, spoiler_hidden: bool) -> Node {
    let around = use_context(&MESSAGE_MEDIA);
    let title = attachment.title.cloned().filter(|title| !title.is_empty());
    let file_name = title.unwrap_or_else(|| attachment.filename.clone());
    let (name, extension) = split_filename(&file_name);
    let shows_text = !place.is_preview && should_preview_attachment(&attachment);
    let card = rem_from_px(ATTACHMENT_CARD_WIDTH);
    let (max_width, min_width) =
        if shows_text { ("50vw".into(), "0".into()) } else { (card.clone(), Str::from(format!("min({card}, 100%)"))) };
    let menu = MediaMenu {
        source_channel: around.channel,
        original_src: url_of(&attachment),
        proxy_url: attachment.proxy_url.cloned().unwrap_or_default(),
        kind: MediaKind::File,
        default_name: attachment.filename.clone(),
        default_alt_text: Some(attachment.filename.clone()),
        place: MediaPlace {
            attachment_id: Some(attachment.id),
            content_hash: attachment.content_hash.cloned(),
            on_delete: around.handle_delete.filter(|_| !place.is_preview),
            ..place
        },
        ..MediaMenu::default()
    };
    let icon = file_type_icon(&extension_of(&file_name));
    let src = proxy_url_of(&attachment);
    let content = if shows_text {
        jsx! { <super::textual_attachment_preview::TextualAttachmentPreview attachment={attachment} spoilerHidden={spoiler_hidden} /> }
    } else {
        jsx! {
            <div className={styles::attachmentContainer} data-flx="channel.embeds.attachments.attachment-file.div">
                <div className={styles::iconContainer} data-flx="channel.embeds.attachments.attachment-file.div--2">{icon}</div>
                <div className={styles::fileInfoContainer} data-flx="channel.embeds.attachments.attachment-file.div--3">
                    <p className={styles::fileName} data-flx="channel.embeds.attachments.attachment-file.p">
                        <span className={styles::fileNameTruncate} data-flx="channel.embeds.attachments.attachment-file.span">{name}</span>
                        <span className={styles::fileExtension} data-flx="channel.embeds.attachments.attachment-file.span--2">{extension}</span>
                    </p>
                    <p className={styles::fileSize} data-flx="channel.embeds.attachments.attachment-file.p--2">
                        {format_file_size(attachment.size)}
                    </p>
                </div>
                <button
                    type="button"
                    onClick={move |e: MouseEvent| {
                        e.prevent_default();
                        download(src.clone(), MediaKind::File, Some(file_name.clone()));
                    }}
                    className={styles::downloadButton}
                    aria-label={tr!("Download")}
                    disabled={attachment.url.value().is_none_or(|url| url.is_empty())}
                    data-flx="channel.embeds.attachments.attachment-file.button.download"
                >
                    <DownloadSimpleIcon
                        size={rem_from_px(20.0)}
                        weight={Weight::Bold}
                        data-flx="channel.embeds.attachments.attachment-file.download-simple-icon"
                    />
                </button>
            </div>
        }
    };
    jsx! {
        <div
            role="group"
            style={style! { "display" => "grid", "width" => "100%", "max-width" => max_width, "min-width" => min_width }}
            className={styles::container}
            onContextMenu={move |e: MouseEvent| {
                if !menu.place.is_preview {
                    open_media_menu(&e, &menu);
                }
            }}
            onMouseDown={|| {
                if let Ok(Some(selection)) = dom::window().get_selection() {
                    let _ = selection.remove_all_ranges();
                }
            }}
            data-flx="channel.embeds.attachments.attachment-file.group.mouse-down"
        >
            {None::<Node>}
            {content}
        </div>
    }
}
