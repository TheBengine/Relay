// SPDX-License-Identifier: AGPL-3.0-or-later
// After FloatingPortal of @floating-ui/react

use super::elements::document_of;
use view::prelude::*;

pub(crate) const PORTAL: &str = "data-floating-ui-portal";

/// What stands inside of a [`FloatingPortal`] knows of it.
#[derive(Clone, PartialEq)]
pub(crate) struct PortalContext {
    pub node: Option<HtmlElement>,
}
pub(crate) static PORTAL_CONTEXT: Context<Option<PortalContext>> = Context::new(|| None);

fn use_portal_node(root: Option<HtmlElement>) -> Option<HtmlElement> {
    let id = use_id();
    let around = use_context(&PORTAL_CONTEXT);
    let node = use_state(|| None::<HtmlElement>);
    let made = use_ref(|| None::<HtmlElement>);
    let shown = node.get();
    use_layout_effect(shown.clone(), move || {
        move || {
            if let Some(shown) = shown {
                shown.remove();
            }
            // Only later, so that another root in the same moment does not make a second one.
            view::queue_microtask(move || made.set(None));
        }
    });
    use_layout_effect((root.clone(), around.clone()), move || {
        if made.with(Option::is_some) {
            return;
        }
        let container = root.or_else(|| around.and_then(|around| around.node)).unwrap_or_else(dom::body);
        let Ok(element) = document_of(&container).create_element("div") else { return };
        element.set_id(&id);
        let _ = element.set_attribute(PORTAL, "");
        let _ = container.append_child(&element);
        let element = element.unchecked_into::<HtmlElement>();
        made.set(Some(element.clone()));
        node.set(Some(element));
    });
    node.get()
}

/// Puts its children at the end of `root`, of the portal it stands in, or of the page.
/// The first picture is empty: the place is made after it.
#[component]
pub fn FloatingPortal(root: Option<HtmlElement>, children: Node) -> Node {
    let node = use_portal_node(root);
    PORTAL_CONTEXT.provide(Some(PortalContext { node: node.clone() }), node.map(|node| portal(children, &node)))
}
