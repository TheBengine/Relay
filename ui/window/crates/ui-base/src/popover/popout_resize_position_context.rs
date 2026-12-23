// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/PopoutResizePositionContext.ts

use crate::floating::Placement;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ResizeOffset {
    pub x: f64,
    pub y: f64,
}

/// One dragging of an edge: the popout does not move by itself meanwhile.
#[derive(Clone, PartialEq)]
pub struct PopoutResizeSession {
    pub update_offset: Callback<ResizeOffset>,
    pub finish: Callback<ResizeOffset>,
}

#[derive(Clone, PartialEq)]
pub struct PopoutResizePositionController {
    pub begin: Callback<(), PopoutResizeSession>,
    pub placement: Option<Placement>,
}

pub static POPOUT_RESIZE_POSITION: Context<Option<PopoutResizePositionController>> = Context::new(|| None);

/// Of the popout it stands in; `None` elsewhere, where the source throws.
pub fn use_popout_resize_position_controller() -> Option<PopoutResizePositionController> {
    use_context(&POPOUT_RESIZE_POSITION)
}

pub fn use_popout_resize_placement() -> Option<Placement> {
    use_context(&POPOUT_RESIZE_POSITION)?.placement
}
