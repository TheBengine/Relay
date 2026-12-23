// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ForwardMessagePreview.tsx

use super::forward_message_preview_content::{
    build_forward_message_preview_thumbnail_url, resolve_forward_message_preview_content,
    ForwardMessagePreviewAttachmentSummary as Summary, ForwardMessagePreviewThumbnail,
};
use super::ForwardMediaSelection;
use base::{tr, Permissions};
use css::{ForwardMessagePreview as styles, Markup as markup_styles};
use icons::{Icon as Sign, ImageIcon, ImagesIcon, PaperclipIcon, PlayCircleIcon};
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use state::{permission, Channel, Message};
use std::rc::Rc;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const ATTACHMENT_ICON_SIZE_WITH_TEXT: f64 = 18.0;
const ATTACHMENT_ICON_SIZE: f64 = 20.0;
const PLAY_ICON_SIZE: f64 = 24.0;
const PLACEHOLDER_ICON_SIZE: f64 = 24.0;

fn can_embed_links_in(channel: Option<&Rc<Channel>>) -> bool {
    channel.is_none_or(|channel| channel.is_private() || permission().can(Permissions::EMBED_LINKS, channel))
}

fn format_attachment_summary(summary: Summary) -> Str {
    match summary {
        Summary::ImagesAndVideos { images, videos } => tr!(
            "{imageCount, plural, one {# image} other {# images}}, {videoCount, plural, one {# video} other {# videos}}",
            imageCount = images,
            videoCount = videos,
        ),
        Summary::Videos(count) => tr!("{count, plural, one {# video} other {# videos}}", count),
        Summary::Images(count) => tr!("{count, plural, one {# image} other {# images}}", count),
        Summary::Files(count) => tr!("{count, plural, one {# file} other {# files}}", count),
    }
}

#[component]
fn AttachmentRow(summary: Summary, has_text: bool) -> Node {
    let icon = match summary {
        Summary::Videos(_) => PlayCircleIcon::ICON,
        Summary::Images(1) => ImageIcon::ICON,
        Summary::ImagesAndVideos { .. } | Summary::Images(_) => ImagesIcon::ICON,
        Summary::Files(_) => PaperclipIcon::ICON,
    };
    let size = rem_from_px(if has_text { ATTACHMENT_ICON_SIZE_WITH_TEXT } else { ATTACHMENT_ICON_SIZE });
    jsx! {
        <div className={styles::attachmentRow} data-flx="messaging.forward-message-preview.forward-message-preview-attachment-row.attachment-row">
            <Sign icon={icon} className={styles::attachmentIcon} size={size} weight="fill" aria-hidden="true"
                data-flx="messaging.forward-message-preview.forward-message-preview-attachment-row.attachment-icon" />
            <span className={cx![styles::attachmentSummary, (has_text, styles::attachmentSummaryWithText)]}
                data-flx="messaging.forward-message-preview.forward-message-preview-attachment-row.attachment-summary">
                {format_attachment_summary(summary)}
            </span>
        </div>
    }
}

#[component]
fn ThumbnailFrame(thumbnail: ForwardMessagePreviewThumbnail, overflow_count: usize) -> Node {
    let has_overflow = overflow_count > 0;
    let picture = if thumbnail.shows_file_placeholder {
        jsx! {
            <PaperclipIcon className={styles::thumbnailPlaceholderIcon} size={rem_from_px(PLACEHOLDER_ICON_SIZE)} weight="fill" aria-hidden="true"
                data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.thumbnail-placeholder-icon" />
        }
    } else {
        jsx! {
            <img className={styles::thumbnailImage} src={build_forward_message_preview_thumbnail_url(&thumbnail)} alt=""
                data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.thumbnail-image" />
        }
    };
    let look = cx![
        styles::thumbnail,
        (thumbnail.shows_file_placeholder, styles::thumbnailPlaceholder),
        (thumbnail.shows_play_icon, styles::thumbnailVideo),
        (thumbnail.is_sensitive, styles::thumbnailSensitive),
        (has_overflow, styles::thumbnailWithOverflow),
    ];
    jsx! {
        <div className={styles::thumbnailStack} data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.thumbnail-stack">
            <div className={look} data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.thumbnail">
                {picture}
                {thumbnail.shows_play_icon.then(|| jsx! {
                    <PlayCircleIcon className={styles::playIcon} size={rem_from_px(PLAY_ICON_SIZE)} weight="fill" aria-hidden="true"
                        data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.play-icon" />
                })}
            </div>
            {has_overflow.then(|| jsx! {
                <span className={styles::overflowCount} aria-hidden="true"
                    data-flx="messaging.forward-message-preview.forward-message-preview-thumbnail-frame.overflow-count">
                    {tr!("+{count}", count = overflow_count)}
                </span>
            })}
        </div>
    }
}

#[component]
pub fn ForwardMessagePreview(message: Rc<Message>, selection: ForwardMediaSelection, embed_channel: Option<Rc<Channel>>) -> Node {
    let preview = resolve_forward_message_preview_content(&message, &selection, can_embed_links_in(embed_channel.as_ref()));
    let (summary, has_text) = (preview.attachment_summary, preview.text.is_some());
    let options = MarkdownOptions {
        message_id: Some(message.id),
        channel_id: Some(message.channel_id),
        mention_channels: preview.mention_channels,
        ..MarkdownOptions::of(MarkdownContext::RestrictedInlinePreview)
    };
    jsx! {
        <div className={styles::preview} data-flx="messaging.forward-message-preview.preview">
            <div className={styles::content} data-flx="messaging.forward-message-preview.content">
                {preview.text.map(|text| jsx! {
                    <div className={cx![markup_styles::markup, styles::message, (summary.is_some(), styles::messageWithAttachments)]}
                        data-flx="messaging.forward-message-preview.message">
                        <SafeMarkdown content={text} options={options} />
                        {preview.is_edited.then(|| jsx! {
                            <span className={styles::edited} data-flx="messaging.forward-message-preview.edited">{" "}{tr!("(edited)")}</span>
                        })}
                    </div>
                })}
                {summary.map(|summary| jsx! { <AttachmentRow summary={summary} hasText={has_text} /> })}
            </div>
            {preview.thumbnail.map(|thumbnail| jsx! { <ThumbnailFrame thumbnail={thumbnail} overflowCount={preview.overflow_count} /> })}
        </div>
    }
}
