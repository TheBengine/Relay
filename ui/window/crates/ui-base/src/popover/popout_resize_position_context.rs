// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/PopoutResizePositionContext.ts

//! While the user pulls at the edge of what stands in a popout, the popout has
//! to move along; whoever places it provides this.

use crate::floating::Placement;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct PopoutResizePositionOffset {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, PartialEq)]
pub struct PopoutResizePositionSession {
    pub update_offset: Callback<PopoutResizePositionOffset>,
    pub finish: Callback<PopoutResizePositionOffset>,
}

#[derive(Clone, PartialEq)]
pub struct PopoutResizePositionController {
    pub begin: Callback<(), PopoutResizePositionSession>,
    pub placement: Option<Placement>,
}

pub static POPOUT_RESIZE_POSITION_CONTEXT: Context<Option<PopoutResizePositionController>> = Context::new(|| None);

/// Where the source throws ("Resizable popout requires a positioning owner"),
/// the console says so and nothing moves.
pub fn use_popout_resize_position_controller() -> PopoutResizePositionController {
    let controller = use_context(&POPOUT_RESIZE_POSITION_CONTEXT);
    let nobody = use_memo(controller.is_none(), || {
        controller.is_none().then(|| {
            web::console::error_1(&"Resizable popout requires a positioning owner".into());
            let ignore = Callback::new(|_| ());
            let session = PopoutResizePositionSession { update_offset: ignore.clone(), finish: ignore };
            PopoutResizePositionController { begin: Callback::new(move |()| session.clone()), placement: None }
        })
    });
    controller.or(nobody).unwrap_or_else(|| unreachable!("one of them is there"))
}

pub fn use_popout_resize_placement() -> Option<Placement> {
    use_context(&POPOUT_RESIZE_POSITION_CONTEXT)?.placement
}
