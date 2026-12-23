// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/focus_ring/FocusRing.ts

use super::focus_ring_context::FOCUS_RING_CONTEXT;
use super::focus_ring_types::{Offset, ShowOpts};
use view::prelude::*;
use view::{Handler, IntoHandler};

/// Shows the ring around its only child while that has the focus.
///
/// Everything else given to it goes on to the child: class names are joined,
/// styles merged, handlers of both run (`FocusRing`'s first), and `data-flx`
/// only fills in when the child has none. `className` and `style` can be
/// written as such, the rest (also what a wrapper such as `Tooltip` adds)
/// comes as `{..attrs}`. A child that is a component gets all of it in its `#[rest]`.
#[component]
pub fn FocusRing(
    children: Node,
    /// Also when something inside the child has the focus.
    within: bool,
    #[default(true)] enabled: bool,
    /// Decides by itself whether the ring shows; needs `ring_target`.
    focused: Option<bool>,
    #[default(Offset::default())] offset: Offset,
    /// Whose focus counts, when it is not the child's; needs `ring_target`.
    focus_target: Option<ElementRef>,
    /// Around what the ring stands, when it is not the child.
    ring_target: Option<ElementRef>,
    ring_class_name: Option<Str>,
    focus_class_name: Option<Str>,
    focus_within_class_name: Option<Str>,
    class_name: Option<Str>,
    style: Option<Style>,
    #[rest] passthrough: Attrs,
) -> Node {
    let is_focused = use_ref(|| false);
    let merged_blur = use_ref(|| None::<Handler>);
    let merged_focus = use_ref(|| None::<Handler>);
    let focus_within = use_state(|| false);
    let is_focus_within = focus_within.get();
    let ring_context = use_context(&FOCUS_RING_CONTEXT);
    let child = children.only();
    let opts = ShowOpts { class_name: ring_class_name, offset, z_index: None };

    use_layout_effect(
        (enabled, ring_context.clone(), opts.clone(), is_focus_within),
        with!((ring_context) move || {
            if enabled && (is_focused.get() || is_focus_within) {
                ring_context.invalidate();
            }
        }),
    );
    use_effect(
        (enabled, ring_context.clone()),
        with!((ring_context) move || {
            if !enabled {
                ring_context.hide();
            }
        }),
    );
    use_effect(
        ring_context.clone(),
        with!((ring_context) move || {
            move || {
                if is_focused.get() {
                    ring_context.hide();
                }
            }
        }),
    );
    use_effect(
        (focused, opts.clone(), ring_context.clone(), ring_target.clone()),
        with!((opts, ring_context, ring_target) move || {
            let (Some(focused), Some(container)) = (focused, ring_target.and_then(|target| target.get())) else { return };
            is_focused.set(focused);
            if focused {
                ring_context.show_for_element(&container, opts);
            } else {
                ring_context.hide();
            }
        }),
    );
    use_layout_effect(
        (within, opts.clone(), focused, ring_context.clone(), focus_target.clone(), ring_target.clone()),
        with!((opts, ring_context, ring_target, focus_target) move || {
            if focused.is_some() {
                return None;
            }
            let target = focus_target?.get()?;
            let container = ring_target?.get()?;
            let on_focus = with!((ring_context) move |event: web::FocusEvent| {
                if event.current_target() == event.target() {
                    is_focused.set(true);
                    ring_context.show_for_element(&container, opts.clone());
                    return;
                }
                focus_within.set(true);
                if within {
                    ring_context.show_for_element(&container, opts.clone());
                }
            });
            let on_blur = move |_: web::FocusEvent| {
                ring_context.hide();
                is_focused.set(false);
                focus_within.set(false);
            };
            Some((
                Listener::with(&target, "focusin", Listen::CAPTURE, on_focus),
                Listener::with(&target, "focusout", Listen::CAPTURE, on_blur),
            ))
        }),
    );
    let managed_blur = use_memo(ring_context.clone(), || {
        let blurred = with!((ring_context) move |event: FocusEvent| {
            ring_context.hide();
            is_focused.set(false);
            focus_within.set(false);
            if let Some(handler) = merged_blur.get() {
                handler.call(event.fired());
            }
        });
        blurred.into_handler()
    });
    let managed_focus = use_memo((ring_target.clone(), within, ring_context.clone(), opts.clone()), || {
        let focused = move |event: FocusEvent| {
            let around = || ring_target.as_ref().and_then(ElementRef::get).unwrap_or_else(|| event.current_target());
            if Some(event.current_target()) == event.target_element() {
                is_focused.set(true);
                ring_context.show_for_element(&around(), opts.clone());
            } else {
                focus_within.set(true);
                if within {
                    ring_context.show_for_element(&around(), opts.clone());
                }
            }
            if let Some(handler) = merged_focus.get() {
                handler.call(event.fired());
            }
        };
        focused.into_handler()
    });

    let own = child.attrs();
    let mut more = Attrs::new().merge(passthrough);
    if own.get("data-flx").is_some() {
        more = more.without(&["data-flx"]);
    }
    if class_name.is_some() {
        more = more.join(Attrs::new().set("class", class_name));
    }
    if let Some(style) = style {
        more = more.join(Attrs::new().set("style", style));
    }
    let mut attrs = own.set("data-focus-ring-managed", "true").join(more);
    if enabled && focus_target.is_none() && focused.is_none() {
        let shown = cx![
            is_focused.get().then_some(focus_class_name).flatten(),
            is_focus_within.then_some(focus_within_class_name).flatten(),
        ];
        // An element always gets a `class`, if only an empty one. What class a component was
        // given in its props cannot be seen here, so it is only told when there is something to add.
        if !shown.is_empty() || matches!(child, Node::Element(_)) {
            let class = cx![attrs.text("class"), shown];
            attrs = attrs.set("class", class);
        }
        merged_blur.set(attrs.handler("focusout"));
        merged_focus.set(attrs.handler("focusin"));
        attrs = attrs.on("focusout", managed_blur).on("focusin", managed_focus);
    }
    child.with_own_attrs(attrs)
}
