// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/overlay/PortalHostContext.tsx

use view::prelude::*;

rx::store!(fn active() -> Obs<Option<HtmlElement>> = Obs::new(None););

/// `None`: nobody said where; `Some(None)`: the body; else that element.
pub static PORTAL_HOST: Context<Option<Option<HtmlElement>>> = Context::new(|| None);

pub fn set_active_portal_host(host: Option<HtmlElement>) {
    active().set(host);
}

pub fn active_portal_host() -> Option<HtmlElement> {
    active().get()
}

/// Where things that float are put: a full screen element or another window, else the body.
pub fn use_portal_host() -> Option<HtmlElement> {
    let global = active().get();
    use_context(&PORTAL_HOST).unwrap_or(global)
}

pub fn resolve_portal_host(host: Option<HtmlElement>) -> HtmlElement {
    host.unwrap_or_else(dom::body)
}

pub fn scope_portal_host_to_document(host: Option<HtmlElement>, document: &web::Document) -> Option<HtmlElement> {
    host.filter(|host| host.owner_document().as_ref() == Some(document))
}
