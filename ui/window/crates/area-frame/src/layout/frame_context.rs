// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FrameContext.ts

use view::Context;

/// Which sides of the frame have a border; what is not said has one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FrameSides {
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
    pub left: bool,
}
impl Default for FrameSides {
    fn default() -> Self {
        Self { top: true, right: true, bottom: true, left: true }
    }
}

pub static FRAME_CONTEXT: Context<Option<FrameSides>> = Context::new(|| None);
