// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/toast/Toasts.tsx

use super::toast::Toast;
use super::toast_anchor::toast_anchor_bottom;
use crate::commands::toast_commands;
use crate::state::toast::toasts;
use css::Toasts as styles;
use ui_base::motion::{AnimatePresence, PresenceMode};
use ui_base::overlay::portal_host::scope_portal_host_to_document;
use ui_base::overlay::use_portal_host;
use view::prelude::*;
use view::web::Document;

#[component]
pub fn Toasts(owner_document: Option<Document>) -> Node {
    let document = owner_document.unwrap_or_else(dom::document);
    let body_portal_root = use_state(|| None::<web::Element>);
    let override_host = scope_portal_host_to_document(use_portal_host(), &document);
    use_effect(document.clone(), with!((document) move || {
        let container = document.create_element("div").ok();
        if let (Some(container), Some(body)) = (&container, document.body()) {
            container.set_id("toast-portal-root");
            let _ = body.append_child(container);
        }
        body_portal_root.set(container.clone());
        move || {
            if let Some(container) = container {
                container.remove();
            }
        }
    }));
    let close_toast = use_callback((), |id: Str| toast_commands::destroy_toast(&id));
    let current = toasts().current().filter(|toast| toast.owner_document == document);
    let Some(root) = override_host.map(Into::into).or_else(|| body_portal_root.get()) else { return Node::Empty };
    let anchor_bottom = current.as_ref().and_then(|_| toast_anchor_bottom());
    let style = anchor_bottom.map(|bottom| style! { "--toast-anchor-bottom" => px(bottom) });
    let shown = jsx! {
        <div className={cx![styles::container, styles::containerDesktop]} style={style} data-flx="ui.toast.toasts.container">
            <AnimatePresence mode={PresenceMode::Wait} data-flx="ui.toast.toasts.animate-presence">
                {current.map(|toast| jsx! {
                    <div key={toast.id.clone()} className={styles::toastWrapper} data-flx="ui.toast.toasts.toast-wrapper">
                        <Toast id={toast.id} closeToast={close_toast} toast={toast.data} />
                    </div>
                })}
            </AnimatePresence>
        </div>
    };
    portal(shown, &root)
}
