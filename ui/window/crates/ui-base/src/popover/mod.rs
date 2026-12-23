// SPDX-License-Identifier: AGPL-3.0-or-later

//! Popouts: small windows that hang on a button.

mod popout_resize_position_context;

pub use popout_resize_position_context::{
    use_popout_resize_placement, use_popout_resize_position_controller, PopoutResizePositionController,
    PopoutResizePositionOffset, PopoutResizePositionSession, POPOUT_RESIZE_POSITION_CONTEXT,
};
