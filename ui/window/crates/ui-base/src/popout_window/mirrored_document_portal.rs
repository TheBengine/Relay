// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popout_window/MirroredDocumentPortal.tsx

use crate::overlay::portal_host::{active_portal_host, set_active_portal_host, PORTAL_HOST};
use crate::utils::desktop_window_behavior::attach_middle_click_autoscroll_paste_guard;
use crate::utils::pointer_activation_focus::defocus_on_focus_target_click;
use crate::utils::window_focus_interaction_guard::WindowFocusInteractionGuard;
use std::cell::Cell;
use std::rc::Rc;
use view::prelude::*;
use view::web::{Document, Window};
use view::IntoCleanup;

#[derive(Clone, PartialEq)]
pub struct MirroredDocumentTarget {
    pub child_window: Window,
    pub container: HtmlElement,
}

/// What stands above this crate and every window needs.
#[derive(Clone, Copy)]
struct Layers {
    before: fn(&Document) -> Node,
    after: fn(&Document) -> Node,
    observe: fn(&Document) -> Cleanup,
}
thread_local! {
    static LAYERS: Cell<Option<Layers>> = const { Cell::new(None) };
}

/// Once at the start, by crate `ui`: `before` draws the `SVGMasks`, `after` the `ModalStack`, `Popouts`,
/// `ContextMenu` and `Toasts` of that document; `observe` is `LayerManager.observeDocument`.
pub fn set_layers_of_document(
    before: fn(&Document) -> Node,
    after: fn(&Document) -> Node,
    observe: fn(&Document) -> Cleanup,
) {
    LAYERS.set(Some(Layers { before, after, observe }));
}

fn has_focus(document: &Document) -> bool {
    document.has_focus().unwrap_or(false)
}

fn use_mirrored_document_portal_host(target: MirroredDocumentTarget) {
    use_effect(
        target.clone(),
        with!((target) move || {
            let MirroredDocumentTarget { child_window, container } = target;
            let document = container.owner_document()?;
            let guard = Rc::new(WindowFocusInteractionGuard::with_focus(&child_window, has_focus(&document)));
            let activate = with!((container) move || set_active_portal_host(Some(container.clone())));
            if has_focus(&document) {
                activate();
            }
            let layers = LAYERS.get().map(|layers| (layers.observe)(&document));
            let paste = attach_middle_click_autoscroll_paste_guard(&child_window);
            let defocus = defocus_on_focus_target_click(&child_window).into_cleanup();
            let focus = Listener::new(&child_window, "focus", with!((guard, activate) move |_: web::Event| {
                guard.set_focused(true);
                activate();
            }));
            let blur = Listener::new(&child_window, "blur", with!((guard) move |_: web::Event| guard.set_focused(false)));
            let touched = ["pointerdown", "focusin", "keydown"].map(|kind| {
                let activate = activate.clone();
                Listener::with(&document, kind, Listen::CAPTURE, move |_: web::Event| activate())
            });
            Some(move || {
                drop((focus, blur, touched));
                if let Some(layers) = layers {
                    layers.run();
                }
                drop(paste);
                defocus.run();
                drop(guard);
                if rx::untracked(active_portal_host).as_ref() == Some(&container) {
                    set_active_portal_host(None);
                }
            })
        }),
    );
}

/// Draws `children` into another document, with the menus, tooltips and windows that open from there.
#[component]
pub fn MirroredDocumentPortal(target: MirroredDocumentTarget, children: Node) -> Node {
    use_mirrored_document_portal_host(target.clone());
    let document = target.container.owner_document();
    let layer = |of: fn(Layers) -> fn(&Document) -> Node| {
        LAYERS.get().zip(document.as_ref()).map(|(layers, document)| of(layers)(document))
    };
    let all = jsx! {
        <>
            {layer(|layers| layers.before)}
            {children}
            {layer(|layers| layers.after)}
        </>
    };
    portal(PORTAL_HOST.provide(Some(Some(target.container.clone())), all), &target.container)
}
