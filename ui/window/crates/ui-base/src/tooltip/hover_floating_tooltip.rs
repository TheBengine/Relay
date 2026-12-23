// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tooltip/{useHoverFloatingTooltip.ts,HoverFloatingTooltipSurface.tsx,HoverFloatingTooltipTrigger.tsx}

use super::{
    is_tooltip_handoff_warm, mark_tooltip_open, on_tooltip_scroll_hide, use_exclusive_tooltip, use_tooltip_portal_root,
};
use crate::accessibility::accessibility;
use crate::floating::*;
use crate::motion::{self, AnimatePresence};
use crate::state::keyboard_mode;
use crate::utils::reduced_motion_animation::{reduced_motion_props, tooltip_motion};
use css::Tooltip as styles;
use view::prelude::*;

/// What [`use_hover_floating_tooltip`] answers, for the trigger and the surface.
#[derive(Clone, PartialEq)]
pub struct HoverFloatingTooltip {
    pub is_open: bool,
    pub is_ready: bool,
    pub x: f64,
    pub y: f64,
    /// `ref=` of what the pointer is on; [`HoverFloatingTooltipTrigger`] gives it.
    pub target_ref: Callback<Option<web::Element>>,
    pub floating_ref: Callback<Option<web::Element>>,
    pub update_position: Callback,
    pub show: Callback,
    pub hide: Callback,
    pub reference_attrs: Attrs,
    pub floating_attrs: Attrs,
}

/// A tooltip the pointer may go into: it stays while the pointer is on its way there.
///
/// ```ignore
/// let tooltip = use_hover_floating_tooltip(500, Placement::TOP);
/// jsx! {
///     <HoverFloatingTooltipTrigger tooltip={&tooltip}><a>"..."</a></HoverFloatingTooltipTrigger>
///     <HoverFloatingTooltipSurface tooltip={&tooltip} data-flx="a.b">...</HoverFloatingTooltipSurface>
/// }
/// ```
pub fn use_hover_floating_tooltip(hover_delay: i32, placement: Placement) -> HoverFloatingTooltip {
    let keyboard = keyboard_mode().enabled();
    let open = use_state(|| false);
    let is_open = open.get();
    let set_open = use_callback((), move |change: OpenChange| open.set(change.open));
    let floating = use_floating(FloatingOptions {
        open: Some(is_open),
        on_open_change: Some(set_open),
        placement,
        strategy: Strategy::Fixed,
        middleware: vec![offset(8), flip(()), shift(8.0)],
        while_mounted: Some(AutoUpdate { ancestor_scroll: false, ..AutoUpdate::default() }),
        ..FloatingOptions::default()
    });
    let open_delay = use_callback(hover_delay, move |()| if is_tooltip_handoff_warm() { 0 } else { hover_delay });
    let hover = use_hover(
        &floating,
        Hover { open_delay, close_delay: 150, safe_polygon: Some(8.0), mouse_only: true, ..Hover::default() },
    );
    let focus = use_focus(&floating, keyboard);
    let interactions = use_interactions([hover, focus]);
    let show = use_callback((), move |()| open.set(true));
    let hide = use_callback((), move |()| open.set(false));
    use_exclusive_tooltip(is_open, hide.clone());
    use_effect(is_open, move || is_open.then(mark_tooltip_open));
    use_effect(is_open, with!((hide) move || is_open.then(|| on_tooltip_scroll_hide(hide))));
    let refs = floating.refs;
    use_effect((is_open, keyboard), with!((hide) move || {
        let reference = refs.dom_reference.get();
        if reference.as_ref().is_some_and(|reference| reference.owner_document() != Some(dom::document())) {
            return;
        }
        let is_hovered = |element: Option<web::Element>| element.is_some_and(|element| element.matches(":hover").unwrap_or(false));
        if is_open && !keyboard && !is_hovered(reference) && !is_hovered(refs.floating.get()) {
            hide.run();
        }
    }));
    HoverFloatingTooltip {
        is_open,
        is_ready: is_open && floating.is_positioned,
        x: floating.x,
        y: floating.y,
        target_ref: floating.set_reference.clone(),
        floating_ref: floating.set_floating.clone(),
        update_position: floating.update.clone(),
        show,
        hide,
        reference_attrs: interactions.reference(Attrs::new()),
        floating_attrs: interactions.floating(Attrs::new()),
    }
}

/// Its only child is what the pointer has to be on.
#[component]
pub fn HoverFloatingTooltipTrigger(tooltip: HoverFloatingTooltip, children: Node) -> Node {
    children.only().with_attrs(tooltip.reference_attrs.refer(tooltip.target_ref))
}

#[component]
pub fn HoverFloatingTooltipSurface(
    tooltip: HoverFloatingTooltip,
    class_name: Option<Str>,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let root = use_tooltip_portal_root(tooltip.is_open, &dom::document());
    let moves = reduced_motion_props(tooltip_motion(), accessibility().use_reduced_motion());
    let (floating_ref, update) = (tooltip.floating_ref.clone(), tooltip.update_position.clone());
    let set_node = use_callback((floating_ref.clone(), update.clone()), move |node: Option<web::Element>| {
        let is_there = node.is_some();
        floating_ref.call(node);
        if is_there {
            update.run();
        }
    });
    if !tooltip.is_open {
        return Node::Empty;
    }
    let place = style! {
        "--hover-floating-tooltip-left" => px(tooltip.x),
        "--hover-floating-tooltip-top" => px(tooltip.y),
        "--hover-floating-tooltip-visibility" => if tooltip.is_ready { "visible" } else { "hidden" },
    };
    jsx! {
        <FloatingPortal root={root}>
            <AnimatePresence>
                <motion::Div ref={set_node} className={cx![styles::hoverFloatingTooltipSurface, class_name]} style={place}
                    initial={moves.initial} animate={moves.animate} exit={moves.exit} transition={moves.transition}
                    {..tooltip.floating_attrs} {..rest}>
                    {children}
                </motion::Div>
            </AnimatePresence>
        </FloatingPortal>
    }
}
