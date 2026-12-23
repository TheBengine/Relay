// SPDX-License-Identifier: AGPL-3.0-or-later
// From RenderReadyImage in fluxer_app/src/features/messaging/components/modals/MediaViewerModal.tsx

use css::MediaViewerModal as styles;
use ui::components::spinner::{Spinner, SpinnerSize};
use ui::utils::image_cache_utils::{has_image, remember_image};
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web::HtmlImageElement;

/// A picture that shows itself first when it can be drawn at once, and a spinner before that.
#[component]
pub fn RenderReadyImage(src: Str, class_name: &'static str, #[rest] rest: Attrs) -> Node {
    let is_ready = use_state(|| false);
    let was_known = use_memo(src.clone(), || has_image(&src));
    let image = use_ref(|| None::<HtmlImageElement>);
    let token = use_ref(|| 0_u32);
    let frame = use_ref(|| None::<Frame>);
    let next_token = move || token.update(|token| {
        *token += 1;
        *token
    });
    let mark_ready = move |image: HtmlImageElement| {
        let own = next_token();
        view::spawn(async move {
            let _ = JsFuture::from(image.decode()).await;
            if token.get() == own {
                frame.set(Some(Frame::next(move |_| is_ready.set(true))));
            }
        });
    };
    let remember = |image: &HtmlImageElement| {
        if let Some(src) = image.get_attribute("src") {
            remember_image(&src, image);
        }
    };
    use_layout_effect(src.clone(), move || {
        next_token();
        frame.set(None);
        let painted = image.get().filter(|image| image.complete() && image.natural_width() > 0);
        is_ready.set(painted.is_some());
        if let Some(image) = painted {
            remember(&image);
            mark_ready(image);
        }
        move || {
            next_token();
            frame.set(None);
        }
    });
    let ready = is_ready.get();
    jsx! {
        <>
            {(!was_known && !ready).then(|| jsx! {
                <span className={styles::placeholder} aria-hidden="true"
                    data-flx="messaging.media-viewer-modal.render-ready-image.placeholder">
                    <Spinner size={SpinnerSize::Large} />
                </span>
            })}
            <img
                {..rest}
                ref={image}
                src={src}
                className={cx![class_name, (!ready, styles::imagePending)]}
                onLoad={move || {
                    if let Some(image) = image.get() {
                        remember(&image);
                        mark_ready(image);
                    }
                }}
                onError={move || is_ready.set(true)}
            />
        </>
    }
}
