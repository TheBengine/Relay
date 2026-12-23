// SPDX-License-Identifier: AGPL-3.0-or-later
// What StreamWatchHoverPopout.tsx and StreamSpectatorsPopout.tsx of fluxer_app/src/features/voice/components have in common

use ui_base::target;
use ui_base::accessibility::accessibility;
use ui_base::floating::*;
use ui_base::motion::{self, AnimatePresence, Transition};
use ui_base::overlay::use_portal_host;
use ui_base::utils::reduced_motion_animation::{reduced_motion_props, MotionAnimation};
use view::prelude::*;

fn popout_motion() -> MotionAnimation {
    MotionAnimation {
        initial: target! { "opacity" => 0, "scale" => 0.98 },
        animate: target! { "opacity" => 1, "scale" => 1 },
        exit: target! { "opacity" => 0, "scale" => 0.98 },
        transition: Transition::new().of("opacity", Transition::tween(0.1)).of("scale", Transition::spring(500.0, 25.0)),
    }
}

/// What floats beside the child while it is open.
#[component]
pub fn HoverPopoutSurface(floating: Floating, attrs: Attrs, z_index: Str, flx: Str, children: Node) -> Node {
    let root = use_portal_host();
    let moves = reduced_motion_props(popout_motion(), accessibility().use_reduced_motion());
    let place = style! {
        "position" => if floating.strategy == Strategy::Fixed { "fixed" } else { "absolute" },
        "left" => px(floating.x),
        "top" => px(floating.y),
        "z-index" => z_index,
        "visibility" => "visible",
        "pointer-events" => "auto",
    };
    jsx! {
        <FloatingPortal root={root}>
            <AnimatePresence>
                {floating.open.then(|| jsx! {
                    <motion::Div key="popout" ref={floating.set_floating.clone()} data-flx={flx} {..attrs} style={place}
                        initial={moves.initial} animate={moves.animate} exit={moves.exit} transition={moves.transition}>
                        {children}
                    </motion::Div>
                })}
            </AnimatePresence>
        </FloatingPortal>
    }
}
