// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/overlay/OverlayContextMenu.tsx

//! What the right button does where nothing has a menu of its own.
//! `getMutedText` is with the dates of the `user` area.

use view::prelude::*;

/// The person an element stands for, as its `data-*` attributes say.
#[derive(Clone, PartialEq, Debug)]
pub struct UserData {
    pub user_id: Str,
    pub guild_id: Option<Str>,
    pub channel_id: Option<Str>,
}

fn parents(element: &web::Element) -> impl Iterator<Item = web::Element> {
    std::iter::successors(Some(element.clone()), |element| element.parent_element())
}

fn find_user_data(element: &web::Element) -> Option<UserData> {
    parents(element).find_map(|element| {
        let read = |name| element.get_attribute(name).filter(|value| !value.is_empty()).map(Str::from);
        let user_id = read("data-user-id")?;
        Some(UserData { user_id, guild_id: read("data-guild-id"), channel_id: read("data-channel-id") })
    })
}

fn is_editable(element: &web::Element) -> bool {
    matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA")
        || parents(element).any(|element| {
            let value = element.get_attribute("contenteditable").map(|value| value.to_lowercase());
            matches!(value.as_deref(), Some("" | "true" | "plaintext-only"))
                || element.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable)
        })
}

/// Listens to `contextmenu` of the document. `open_for_user` opens the menu of a person and answers
/// whether it knows them. The menu of the browser stays for text, links and pictures.
pub fn handle_context_menu(event: &web::MouseEvent, open_for_user: impl FnOnce(UserData, &web::MouseEvent) -> bool) {
    let Some(target) = event.target().and_then(|target| target.dyn_into::<web::Element>().ok()) else { return };
    if find_user_data(&target).is_some_and(|user| open_for_user(user, event)) {
        event.prevent_default();
        event.stop_propagation();
        return;
    }
    let selected = dom::window().get_selection().ok().flatten().is_some_and(|selection| !String::from(selection.to_string()).is_empty());
    let on_link = || {
        parents(&target).any(|element| {
            element.dyn_ref::<web::HtmlAnchorElement>().is_some_and(|link| !link.href().is_empty())
                || element.dyn_ref::<web::HtmlImageElement>().is_some_and(|image| !image.src().is_empty())
        })
    };
    if !is_editable(&target) && !selected && !on_link() {
        event.prevent_default();
    }
}
