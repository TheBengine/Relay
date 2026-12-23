// SPDX-License-Identifier: AGPL-3.0-or-later
// After FloatingPortal of @floating-ui/react

use super::elements::{contains, document_of};
use super::tabbable::{disable_focus_inside, enable_focus_inside};
use view::prelude::*;

pub(crate) const PORTAL: &str = "data-floating-ui-portal";

/// What stands inside of a [`FloatingPortal`] knows of it.
#[derive(Clone, PartialEq)]
pub(crate) struct PortalContext {
    pub node: Option<HtmlElement>,
    /// Whether what a focus manager in it looks after is open; `None` without a manager.
    pub manager: State<Option<bool>>,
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
    let manager = use_state(|| None::<bool>);
    let managed = manager.get();
    // A window under another one has let go of its manager. In the source its listeners come too late to see the
    // focus leave; here they would see it, and Tab would find nothing in the window once it is on top again.
    let was_managed = use_ref(|| false);
    if managed.is_some() {
        was_managed.set(true);
    }
    // Tab goes by what is in the portal, unless the focus is in there already.
    use_effect((node.clone(), managed.is_some()), with!((node) move || {
        let node = node.filter(|_| managed.is_none() && !was_managed.get());
        node.map_or(Vec::new(), |node| {
            let listen = |kind, manage: fn(&web::Element)| {
                Listener::with(&node, kind, Listen::CAPTURE, with!((node) move |event: web::FocusEvent| {
                    let related = event.related_target();
                    if !contains(Some(&node), related.as_ref().map(|related| related.unchecked_ref())) {
                        manage(&node);
                    }
                }))
            };
            vec![listen("focusin", enable_focus_inside), listen("focusout", disable_focus_inside)]
        })
    }));
    use_effect((node.clone(), managed), with!((node) move || {
        if let Some(node) = node.filter(|_| managed != Some(true)) {
            enable_focus_inside(&node);
        }
    }));
    PORTAL_CONTEXT.provide(Some(PortalContext { node: node.clone(), manager }), node.map(|node| portal(children, &node)))
}
