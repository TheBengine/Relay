// SPDX-License-Identifier: AGPL-3.0-or-later
// From ThumbnailImage, ThumbnailVideo and the row of small pictures in
// fluxer_app/src/features/messaging/components/modals/MediaModal.tsx

use crate::messaging::media_viewer_item_utils::MediaKind;
use base::tr;
use css::MediaModal as styles;
use std::rc::Rc;
use ui::scroller::{ScrollAxis, Scroller};
use ui::FocusRing;
use view::prelude::*;
use web::{HtmlButtonElement, HtmlElement};

#[derive(Clone, PartialEq)]
pub struct MediaThumbnail {
    pub src: Str,
    pub alt: Str,
    pub kind: MediaKind,
}

#[component]
fn ThumbnailImage(src: Str, alt: Str) -> Node {
    jsx! {
        <img src={src} alt={alt} className={styles::thumbnailImage} draggable={false}
            data-flx="messaging.media-modal.thumbnail-image" />
    }
}

/// `on_select` is told which one was chosen, with a click or with the keys.
#[component]
pub fn Thumbnails(
    thumbnails: Rc<[MediaThumbnail]>,
    current_index: usize,
    on_select: Callback<usize>,
    on_hover: Callback<bool>,
    root_ref: Ref<Option<HtmlElement>>,
) -> Node {
    let count = thumbnails.len();
    let handle_key_down = Callback::new(with!((on_select) move |e: KeyboardEvent| {
        let next = match e.key().as_str() {
            "ArrowRight" | "ArrowDown" => (current_index + 1) % count,
            "ArrowLeft" | "ArrowUp" => (current_index + count - 1) % count,
            "Home" => 0,
            "End" => count - 1,
            _ => return,
        };
        if next == current_index {
            return;
        }
        e.prevent_default();
        e.stop_propagation();
        on_select.call(next);
        let buttons = root_ref.get().and_then(|row| row.query_selector_all("[role=option]").ok());
        if let Some(button) = buttons.and_then(|buttons| buttons.item(next as u32)) {
            let _ = button.unchecked_ref::<HtmlButtonElement>().focus();
        }
    }));
    let one = |(index, thumbnail): (usize, &MediaThumbnail)| {
        let is_selected = index == current_index;
        let content = match thumbnail.kind {
            MediaKind::Video | MediaKind::Gifv => jsx! {
                <video className={styles::thumbnailVideo} src={thumbnail.src.clone()} muted playsInline preload="metadata"
                    aria-label={thumbnail.alt.clone()} data-flx="messaging.media-modal.thumbnail-video" />
            },
            MediaKind::Audio => jsx! {
                <div className={styles::thumbnailPlaceholder} data-flx="messaging.media-modal.thumbnail-placeholder">
                    {tr!("Audio")}
                </div>
            },
            _ => jsx! { <ThumbnailImage src={thumbnail.src.clone()} alt={thumbnail.alt.clone()} /> },
        };
        let wrapper = cx![
            styles::thumbnailImageWrapper,
            (index == 0, styles::thumbnailImageWrapperFirst),
            (index == count - 1, styles::thumbnailImageWrapperLast)
        ];
        jsx! {
            <FocusRing key={format!("{}-{index}", thumbnail.src)} offset={-2.0}>
                <button
                    type="button"
                    role="option"
                    aria-selected={is_selected}
                    aria-label={thumbnail.alt.clone()}
                    className={cx![styles::thumbnailButton, (is_selected, styles::thumbnailButtonSelected)]}
                    tabIndex={if is_selected { 0 } else { -1 }}
                    onClick={with!((on_select) move || on_select.call(index))}
                    onKeyDown={handle_key_down.clone()}
                    data-flx="messaging.media-modal.thumbnail-button.thumbnail-select"
                >
                    <div className={wrapper} data-flx="messaging.media-modal.thumbnail-image-wrapper">{content}</div>
                </button>
            </FocusRing>
        }
    };
    let (enter, leave) = (on_hover.clone(), on_hover);
    jsx! {
        <div
            ref={root_ref}
            className={styles::thumbnailCarouselWrapper}
            onPointerEnter={move || enter.call(true)}
            onPointerLeave={move || leave.call(false)}
            data-flx="messaging.media-modal.thumbnail-carousel-wrapper"
        >
            <Scroller
                className={styles::thumbnailCarouselScroller}
                orientation={ScrollAxis::Horizontal}
                fade={false}
                key="media-modal-thumbnail-carousel-scroller"
                role="listbox"
                aria-label={tr!("Attachment thumbnails")}
                onKeyDown={Some(handle_key_down.clone())}
                data-flx="messaging.media-modal.thumbnail-carousel-scroller.thumbnail-key-down"
            >
                <div className={styles::thumbnailCarousel} data-flx="messaging.media-modal.thumbnail-carousel">
                    {thumbnails.iter().enumerate().map(one).collect::<Vec<_>>()}
                </div>
            </Scroller>
        </div>
    }
}
