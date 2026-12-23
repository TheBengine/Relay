// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardMessagePreview.tsx

use super::forward_message_preview_content::{
    build_thumbnail_url, resolve_forward_message_preview_content, AttachmentSummary, Thumbnail,
};
use super::MediaSelection;
use base::{tr, Permissions};
use css::{ForwardMessagePreview as styles, Markup};
use icons::{ImageIcon, ImagesIcon, PaperclipIcon, PlayCircleIcon, Weight};
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use state::{permission, Channel, Message};
use std::rc::Rc;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const ATTACHMENT_ICON_SIZE_WITH_TEXT: f64 = 18.0;
const ATTACHMENT_ICON_SIZE: f64 = 20.0;
const PLAY_ICON_SIZE: f64 = 24.0;
const PLACEHOLDER_ICON_SIZE: f64 = 24.0;

fn format_attachment_summary(summary: AttachmentSummary) -> Str {
    match summary {
        AttachmentSummary::ImagesAndVideos { images, videos } => tr!(
            "{imageCount, plural, one {# image} other {# images}}, {videoCount, plural, one {# video} other {# videos}}",
            imageCount = images,
            videoCount = videos
        ),
        AttachmentSummary::Videos(count) => tr!("{count, plural, one {# video} other {# videos}}", count = count),
        AttachmentSummary::Images(count) => tr!("{count, plural, one {# image} other {# images}}", count = count),
        AttachmentSummary::Files(count) => tr!("{count, plural, one {# file} other {# files}}", count = count),
    }
}

fn attachment_row(summary: AttachmentSummary, has_text: bool) -> Node {
    let size = rem_from_px(if has_text { ATTACHMENT_ICON_SIZE_WITH_TEXT } else { ATTACHMENT_ICON_SIZE });
    let class = styles::attachmentIcon;
    let flx = "messaging.forward-message-preview.forward-message-preview-attachment-row.attachment-icon";
    let icon = match summary {
        AttachmentSummary::ImagesAndVideos { .. } | AttachmentSummary::Images(2..) => jsx! {
            <ImagesIcon className={class} size={size} weight={Weight::Fill} aria-hidden={true} data-flx={flx} />
        },
        AttachmentSummary::Images(_) => jsx! {
            <ImageIcon className={class} size={size} weight={Weight::Fill} aria-hidden={true} data-flx={flx} />
        },
        AttachmentSummary::Videos(_) => jsx! {
            <PlayCircleIcon className={class} size={size} weight={Weight::Fill} aria-hidden={true} data-flx={flx} />
        },
        AttachmentSummary::Files(_) => jsx! {
            <PaperclipIcon className={class} size={size} weight={Weight::Fill} aria-hidden={true} data-flx={flx} />
        },
    };
    jsx! {
        <div className={styles::attachmentRow}
            data-flx="messaging.forward-message-preview.forward-message-preview-attachment-row.attachment-row">
            {icon}
            <span className={cx![styles::attachmentSummary, (has_text, styles::attachmentSummaryWithText)]}
                data-flx="messaging.forward-message-preview.forward-message-preview-attachment-row.attachment-summary">
                {format_attachment_summary(summary)}
            </span>
        </div>
    }
}

fn thumbnail_frame(thumbnail: &Thumbnail, overflow_count: usize) -> Node {
    let has_overflow = overflow_count > 0;
    let picture = if thumbnail.shows_file_placeholder {
        jsx! {
            <PaperclipIcon className={styles::thumbnailPlaceholderIcon} size={rem_from_px(PLACEHOLDER_ICON_SIZE)} weight={Weight::Fill}
                aria-hidden={true}
                data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.thumbnail-placeholder-icon" />
        }
    } else {
        jsx! {
            <img className={styles::thumbnailImage} src={build_thumbnail_url(thumbnail)} alt=""
                data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.thumbnail-image" />
        }
    };
    let class_name = cx![
        styles::thumbnail,
        (thumbnail.shows_file_placeholder, styles::thumbnailPlaceholder),
        (thumbnail.shows_play_icon, styles::thumbnailVideo),
        (thumbnail.is_sensitive, styles::thumbnailSensitive),
        (has_overflow, styles::thumbnailWithOverflow)
    ];
    jsx! {
        <div className={styles::thumbnailStack}
            data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.thumbnail-stack">
            <div className={class_name} data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.thumbnail">
                {picture}
                {thumbnail.shows_play_icon.then(|| jsx! {
                    <PlayCircleIcon className={styles::playIcon} size={rem_from_px(PLAY_ICON_SIZE)} weight={Weight::Fill} aria-hidden={true}
                        data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.play-icon" />
                })}
            </div>
            {has_overflow.then(|| jsx! {
                <span className={styles::overflowCount} aria-hidden={true}
                    data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.overflow-count">
                    {tr!("+{count}", count = overflow_count)}
                </span>
            })}
        </div>
    }
}

/// `embed_channel`: whether previews may be shown there decides whether they are shown here.
#[component]
pub fn ForwardMessagePreview(message: Rc<Message>, media_selection: MediaSelection, embed_channel: Option<Rc<Channel>>) -> Node {
    let can_embed_links = embed_channel
        .is_none_or(|channel| channel.guild_id.is_none() || permission().can(Permissions::EMBED_LINKS, &*channel));
    let preview = resolve_forward_message_preview_content(&message, &media_selection, can_embed_links);
    let has_text = preview.text.is_some();
    let has_attachments = preview.attachment_summary.is_some();
    let options = MarkdownOptions {
        message_id: Some(message.id),
        channel_id: Some(message.channel_id),
        mention_channels: Rc::new(preview.mention_channels),
        ..MarkdownOptions::of(MarkdownContext::RestrictedInlinePreview)
    };
    jsx! {
        <div className={styles::preview} data-flx="messaging.forward-message-preview.preview">
            <div className={styles::content} data-flx="messaging.forward-message-preview.content">
                {preview.text.map(|text| jsx! {
                    <div className={cx![Markup::markup, styles::message, (has_attachments, styles::messageWithAttachments)]}
                        data-flx="messaging.forward-message-preview.message">
                        <SafeMarkdown content={text} options={options} />
                        {preview.is_edited.then(|| jsx! {
                            <span className={styles::edited} data-flx="messaging.forward-message-preview.edited">
                                {" "}
                                {tr!("(edited)")}
                            </span>
                        })}
                    </div>
                })}
                {preview.attachment_summary.map(|summary| attachment_row(summary, has_text))}
            </div>
            {preview.thumbnail.map(|thumbnail| thumbnail_frame(&thumbnail, preview.overflow_count))}
        </div>
    }
}
