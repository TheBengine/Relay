// SPDX-License-Identifier: AGPL-3.0-or-later
// From SortableAttachmentItem, VideoPreviewModal and the thumbnails in
// fluxer_app/src/features/channel/components/ChannelAttachmentArea.tsx

use super::attachment_action_bar::{AttachmentActionBar, AttachmentActionBarButton};
use base::constants::channel_constants::message_attachment_flags::IS_SPOILER;
use base::tr;
use css::ChannelAttachmentArea as styles;
use icons::{FileAudioIcon, FileCodeIcon, FileIcon, FilePdfIcon, FileTextIcon, FileZipIcon, Icon, IconRef, TrashIcon, Weight};
use shared::expressions::upload::format_file_size;
use state::messaging::composer_key::ComposerKey;
use state::messaging::upload::cloud_upload::UploadStatus;
use state::messaging::upload::local_attachment_preview_utils::{has_renderable_local_preview, is_embeddable_image_file};
use state::messaging::upload::{cloud_upload, CloudAttachment, LocalFile};
use state::slots::{self, LocalMedia};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::modal;
use ui_base::dnd::{
    compute_horizontal_drop_position, get_empty_image, use_drag, use_drop, DragPreviewOptions, DragSpec, DropSpec, RelativePosition,
};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const DRAG_TYPE: &str = "attachment";
const CODE_EXTENSIONS: [&str; 18] = [
    "js", "ts", "jsx", "tsx", "html", "css", "json", "xml", "py", "java", "cpp", "c", "cs", "php", "rb", "go", "rs", "swift",
];
const ARCHIVE_TYPES: [&str; 4] =
    ["application/zip", "application/x-zip-compressed", "application/x-rar-compressed", "application/x-7z-compressed"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttachmentDragItem {
    pub id: u64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttachmentDropResult {
    pub target_id: u64,
    pub position: RelativePosition,
}

fn last_part(name: &str) -> String {
    name.rsplit('.').next().unwrap_or_default().to_lowercase()
}

fn get_file_extension(name: &str) -> String {
    Some(last_part(name)).filter(|part| part.encode_utf16().count() <= 4).unwrap_or_default()
}

fn get_file_icon(file: &LocalFile) -> IconRef {
    let (kind, extension) = (file.kind.to_lowercase(), last_part(&file.name));
    let extension = extension.as_str();
    match kind.as_str() {
        kind if kind.starts_with("audio/") => FileAudioIcon::ICON,
        "application/pdf" => FilePdfIcon::ICON,
        kind if kind.starts_with("text/") || ["txt", "md", "markdown", "rtf"].contains(&extension) => FileTextIcon::ICON,
        kind if ARCHIVE_TYPES.contains(&kind) || ["zip", "rar", "7z", "tar", "gz"].contains(&extension) => FileZipIcon::ICON,
        kind if kind.starts_with("application/") && CODE_EXTENSIONS.contains(&extension) => FileCodeIcon::ICON,
        _ => FileIcon::ICON,
    }
}

/// The film large, while it is still only here.
#[component]
fn VideoPreviewModal(attachment: Rc<CloudAttachment>) -> Node {
    let url = use_state(|| None::<Str>);
    use_effect((), with!((attachment) move || {
        let made = web::Url::create_object_url_with_blob(attachment.file.file.as_ref()?).ok()?;
        url.set(Some(made.clone().into()));
        Some(Cleanup::new(move || {
            let _ = web::Url::revoke_object_url(&made);
        }))
    }));
    let Some(src) = url.get() else { return Node::Empty };
    let film = LocalMedia { src, width: attachment.width, height: attachment.height, filename: attachment.filename.clone() };
    jsx! {
        <modal::Root class_name={styles::videoModal} on_close={Callback::<()>::new(|()| modal_commands::pop())}
            data-flx="channel.channel-attachment-area.video-preview-modal.video-modal">
            <modal::ScreenReaderLabel text={tr!("Video")} />
            <modal::InsetCloseButton onClick={|| modal_commands::pop()}
                data-flx="channel.channel-attachment-area.video-preview-modal.modal-inset-close-button.close" />
            <div className={styles::videoContainer} data-flx="channel.channel-attachment-area.video-preview-modal.video-container">
                {slots::LOCAL_VIDEO.call(film)}
            </div>
        </modal::Root>
    }
}

/// Nothing when it cannot be shown.
#[component]
fn Thumbnail(src: Option<Str>, alt: Str, spoiler: bool, flx: &'static str) -> Node {
    let has_error = use_state(|| false);
    let Some(src) = src.filter(|src| !src.is_empty() && !has_error.get()) else { return Node::Empty };
    jsx! {
        <img src={src} className={cx![styles::media, spoiler.then_some(styles::spoiler)]} aria-hidden={true} alt={alt}
            onError={move || has_error.set(true)} data-flx={flx} />
    }
}

#[component]
pub fn SortableAttachmentItem(
    attachment: Rc<CloudAttachment>,
    composer_key: ComposerKey,
    is_sorting_list: bool,
    on_attachment_drop: Callback<(AttachmentDragItem, AttachmentDropResult)>,
    on_drag_state_change: Callback<bool>,
) -> Node {
    let id = attachment.id;
    let item_ref = use_ref(|| None::<web::Element>);
    let spoiler_hidden = use_state(|| true);
    let drop_indicator = use_state(|| None::<RelativePosition>);
    let is_spoiler = attachment.flags & IS_SPOILER != 0;
    let (is_dragging, connect_drag, preview) = use_drag((id, on_drag_state_change.clone()), || {
        let told = on_drag_state_change.clone();
        DragSpec::new(DRAG_TYPE)
            .item_with(move |_| {
                told.call(true);
                Rc::new(AttachmentDragItem { id })
            })
            .end(move |_, _| {
                on_drag_state_change.call(false);
                drop_indicator.set(None);
            })
            .collect(|monitor| monitor.is_dragging())
    });
    use_effect(preview.clone(), move || {
        let options = DragPreviewOptions { capture_dragging_state: true, ..DragPreviewOptions::default() };
        preview.connect_with(&get_empty_image(), options);
    });
    let (is_over, connect_drop) = use_drop((id, on_attachment_drop.clone()), || {
        let side = move |at| Some(compute_horizontal_drop_position(at, &item_ref.get()?.get_bounding_client_rect()));
        DropSpec::<AttachmentDragItem>::new([DRAG_TYPE])
            .can_drop(move |item, _| item.id != id)
            .hover(move |item, monitor| {
                if item.id == id {
                    drop_indicator.set(None);
                } else if let Some(side) = monitor.get_client_offset().and_then(side) {
                    drop_indicator.set(Some(side));
                }
            })
            .drop(move |item, monitor| {
                let position = monitor.get_client_offset().and_then(side).filter(|_| monitor.can_drop());
                drop_indicator.set(None);
                let result = AttachmentDropResult { target_id: id, position: position? };
                on_attachment_drop.call((*item, result));
                Some(result)
            })
            .collect(|monitor| monitor.is_over_shallow())
    });
    // Also when the pointer came and went between two drawings, where `is_over` was never seen to change.
    use_effect((is_over, drop_indicator.get().is_some()), move || {
        if !is_over {
            drop_indicator.set(None);
        }
    });
    let set_refs = use_callback((connect_drag.clone(), connect_drop.clone()), move |node: Option<web::Element>| {
        item_ref.set(node.clone());
        connect_drag.call(node.clone());
        connect_drop.call(node);
    });
    use_effect(is_spoiler, move || {
        if is_spoiler {
            spoiler_hidden.set(true);
        }
    });

    let is_image = is_embeddable_image_file(&attachment.file);
    let is_video = attachment.file.kind.starts_with("video/");
    let is_hidden = is_spoiler && spoiler_hidden.get();
    let open = with!((attachment) move || {
        if is_hidden {
            spoiler_hidden.set(false);
        } else if is_image {
            let Some(src) = attachment.preview_url.clone().filter(|src| !src.is_empty()) else { return };
            let (width, height, filename) = (attachment.width, attachment.height, attachment.file.name.clone());
            slots::SHOW_LOCAL_PICTURE.call(LocalMedia { src, width, height, filename });
        } else if is_video {
            let attachment = attachment.clone();
            modal_commands::push(move || jsx! { <VideoPreviewModal attachment={attachment.clone()} /> });
        }
    });
    let name = attachment.filename.clone();
    let is_media = has_renderable_local_preview(&attachment.file, attachment.preview_url.as_deref(), attachment.thumbnail_url.as_deref());
    let picture = match () {
        _ if is_media && is_image => jsx! {
            <Thumbnail src={attachment.preview_url.clone()} alt={name.clone()} spoiler={is_hidden}
                flx="channel.channel-attachment-area.image-thumbnail.media" />
        },
        _ if is_media => jsx! {
            <Thumbnail src={attachment.thumbnail_url.clone()} alt={name.clone()} spoiler={is_hidden}
                flx="channel.channel-attachment-area.video-thumbnail.media" />
        },
        _ => jsx! {
            <Icon icon={get_file_icon(&attachment.file)} className={cx![styles::iconImage, is_hidden.then_some(styles::spoiler)]}
                weight={Weight::Fill} aria-label={name.clone()}
                data-flx="channel.channel-attachment-area.sortable-attachment-item.icon-image" />
        },
    };
    let part = |name: &str| format!("channel.channel-attachment-area.sortable-attachment-item.{name}{}", if is_media { "" } else { "--2" });
    let (frame, frame_flx) = if is_media { (styles::mediaContainer, "media-container") } else { (styles::icon, "icon") };
    let remove = with!((composer_key) move || cloud_upload().remove_attachment(&composer_key, id));
    let style = style! {
        "width" => "200px", "height" => "200px", "position" => "relative",
        "opacity" => if is_dragging { "0.5" } else { "1" },
        "cursor" => if is_dragging { "grabbing" } else { "default" },
    };
    jsx! {
        <li ref={set_refs} style={style} tabIndex={-1}
            className={cx![
                styles::upload,
                (drop_indicator.get() == Some(RelativePosition::Before)).then_some(styles::dropIndicatorLeft),
                (drop_indicator.get() == Some(RelativePosition::After)).then_some(styles::dropIndicatorRight)
            ]}
            data-flx="channel.channel-attachment-area.sortable-attachment-item.upload">
            <div className={styles::uploadContainer} data-flx="channel.channel-attachment-area.sortable-attachment-item.upload-container">
                <div className={frame} data-flx={format!("channel.channel-attachment-area.sortable-attachment-item.{frame_flx}")}>
                    <button type="button" className={styles::clickableMedia} onClick={open}
                        aria-label={(!is_hidden).then(|| tr!("Attachment {pendingFilename}", pendingFilename = &name))}
                        data-flx={part("clickable-media.button")}>
                        <div className={cx![styles::spoilerContainer, is_hidden.then_some(styles::hidden), is_hidden.then_some(styles::hiddenSpoiler)]}
                            data-flx={part("spoiler-container")}>
                            {is_hidden.then(|| jsx! {
                                <div className={cx![styles::spoilerWarning, styles::obscureWarning]} data-flx={part("spoiler-warning")}>
                                    {tr!("Spoiler")}
                                </div>
                            })}
                            <div className={styles::spoilerInnerContainer} aria-hidden={is_hidden} data-flx={part("spoiler-inner-container")}>
                                <div className={styles::spoilerWrapper} data-flx={part("spoiler-wrapper")}>
                                    {picture}
                                    <div className={styles::tags} data-flx={part("tags")}>
                                        {(is_spoiler && !is_hidden).then(|| jsx! {
                                            <span className={styles::altTag} data-flx={part("alt-tag")}>{tr!("Spoiler")}</span>
                                        })}
                                    </div>
                                </div>
                            </div>
                        </div>
                    </button>
                </div>
                <div className={styles::filenameContainer} data-flx="channel.channel-attachment-area.sortable-attachment-item.filename-container">
                    <Tooltip text={name.clone()}>
                        <div className={styles::filename} data-flx="channel.channel-attachment-area.sortable-attachment-item.filename">
                            {name.clone()}
                        </div>
                    </Tooltip>
                    <div className={styles::fileDetails} data-flx="channel.channel-attachment-area.sortable-attachment-item.file-details">
                        <span className={styles::fileSize} data-flx="channel.channel-attachment-area.sortable-attachment-item.file-size">
                            {format_file_size(attachment.file.size)}
                        </span>
                        <span className={styles::fileExtension} data-flx="channel.channel-attachment-area.sortable-attachment-item.file-extension">
                            {get_file_extension(&name)}
                        </span>
                    </div>
                </div>
                {(!is_sorting_list).then(|| jsx! {
                    <div className={styles::actionBarContainer}
                        data-flx="channel.channel-attachment-area.sortable-attachment-item.action-bar-container">
                        {if attachment.status == UploadStatus::Failed {
                            jsx! {
                                <div className={styles::actionBar} data-flx="channel.channel-attachment-area.sortable-attachment-item.action-bar">
                                    <AttachmentActionBarButton icon={TrashIcon::ICON} label={tr!("Remove attachment")} danger={true}
                                        on_click={Callback::<()>::new(move |()| remove())} />
                                </div>
                            }
                        } else {
                            jsx! { <AttachmentActionBar composer_key={composer_key} attachment={attachment} /> }
                        }}
                    </div>
                })}
            </div>
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extension_is_named_when_it_is_short() {
        assert_eq!(["a.PNG", "b.markdown", "c.jpeg", "LICENSE", "abc"].map(get_file_extension), ["png", "", "jpeg", "", "abc"]);
    }

    #[test]
    fn the_icon_says_what_kind_of_file_it_is() {
        let icon = |name: &'static str, kind: &'static str| get_file_icon(&LocalFile { name: name.into(), kind: kind.into(), ..Default::default() });
        assert!(icon("a.mp3", "audio/mpeg") == FileAudioIcon::ICON);
        assert!(icon("a.rs", "application/octet-stream") == FileCodeIcon::ICON);
        assert!(icon("a.rs", "") == FileIcon::ICON);
        assert!(icon("a.md", "") == FileTextIcon::ICON);
        assert!(icon("a.tar", "") == FileZipIcon::ICON);
    }
}
