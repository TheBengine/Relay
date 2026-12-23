// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GlobalOverlays.tsx
// with features/app/components/dialogs/Modals.tsx (without the media viewer, which area-media draws),
// features/platform/hooks/useAppStorageDegradedNotice.ts and `handleContextMenu` of lib/overlay/OverlayContextMenu.tsx

use crate::awaiting::user_area::{
    open_person_context_menu, show_info_toast, start_layer_manager, ContextMenu, Popouts, Toasts, VoiceOverlays,
};
use base::{tr, Id};
use css::GlobalOverlays as styles;
use std::cell::Cell;
use ui::dialogs::ModalStack;
use state::slots::MEDIA_VIEWER;
use view::prelude::*;

pub const MEDIA_VIEWER_PORTAL_ROOT_ID: &str = "media-viewer-portal-root";
const STORAGE_UNAVAILABLE_TIMEOUT_MS: u32 = 15_000;

thread_local! { static NOTICE_SHOWN: Cell<bool> = const { Cell::new(false) }; }

fn use_app_storage_degraded_notice() {
    use_effect((), || {
        rx::autorun(|| {
            if host::storage::app().degraded().is_some() && !NOTICE_SHOWN.replace(true) {
                let text = tr!("This browser can't save Relay's data. You'll need to sign in again after you close it.");
                show_info_toast(text, STORAGE_UNAVAILABLE_TIMEOUT_MS);
            }
        })
    });
}

fn with_parents(element: &web::Element) -> impl Iterator<Item = web::Element> {
    std::iter::successors(Some(element.clone()), |element| element.parent_element())
}

/// The person of `data-user-id` around the element, with community and channel.
fn find_user_data(element: &web::Element) -> Option<(Id, Option<Id>, Option<Id>)> {
    with_parents(element).find_map(|element| {
        let id = |name: &str| element.get_attribute(name).as_deref().and_then(Id::parse);
        Some((id("data-user-id")?, id("data-guild-id"), id("data-channel-id")))
    })
}

fn is_editable_context_menu_target(target: &web::Element) -> bool {
    with_parents(target).any(|element| {
        let content_editable = element.get_attribute("contenteditable").map(|value| value.to_lowercase());
        matches!(content_editable.as_deref(), Some("" | "true" | "plaintext-only"))
            || element.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable)
    })
}

/// The browser's own menu stays for text, links, pictures and fields only.
fn handle_context_menu(event: web::MouseEvent) {
    let Some(target) = event.target().and_then(|target| target.dyn_into::<web::Element>().ok()) else { return };
    if let Some((user, guild, channel)) = find_user_data(&target) {
        if open_person_context_menu(&event, user, guild, channel) {
            event.prevent_default();
            event.stop_propagation();
            return;
        }
    }
    let has_address = with_parents(&target).any(|element| {
        element.dyn_ref::<web::HtmlAnchorElement>().is_some_and(|link| !link.href().is_empty())
            || element.dyn_ref::<web::HtmlImageElement>().is_some_and(|image| !image.src().is_empty())
    });
    let is_field = matches!(target.tag_name().as_str(), "INPUT" | "TEXTAREA") || is_editable_context_menu_target(&target);
    let has_selection = || {
        let selection = dom::window().get_selection().ok().flatten();
        selection.is_some_and(|selection| !String::from(selection.to_string()).is_empty())
    };
    if !is_field && !has_address && !has_selection() {
        event.prevent_default();
    }
}

#[component]
pub fn GlobalOverlays() -> Node {
    use_app_storage_degraded_notice();
    use_effect((), || {
        start_layer_manager();
        Listener::new(&dom::document(), "contextmenu", handle_context_menu)
    });
    jsx! {
        <>
            <div className={css::Modals::modals} data-overlay-pass-through="true" data-flx="app.modals.modals">
                {MEDIA_VIEWER.is_filled().then(|| MEDIA_VIEWER.call(()))}
                <ModalStack />
            </div>
            <Popouts ownerDocument={dom::document()} />
            <div id={MEDIA_VIEWER_PORTAL_ROOT_ID} className={styles::mediaViewerPortal} data-overlay-pass-through="true"
                data-media-viewer-portal-root="true" data-flx="app.global-overlays.media-viewer-portal" />
            <ContextMenu ownerDocument={dom::document()} />
            <Toasts />
            <VoiceOverlays />
        </>
    }
}
