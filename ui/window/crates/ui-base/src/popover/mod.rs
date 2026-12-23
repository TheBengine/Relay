// SPDX-License-Identifier: AGPL-3.0-or-later

//! What opens beside something when it is clicked: menus, pickers, profiles.
//!
//! ```ignore
//! <Popout position={Placement::BOTTOM_START} render={with!((user) move |popout: PopoutRender| jsx! {
//!     <UserMenu user={&user} onClose={popout.on_close} />
//! })}>
//!     <button>"Open"</button>
//! </Popout>
//! ```
//! `<Popouts />` stands once in every window and shows them. From elsewhere:
//! `popouts().open(PopoutDefinition::new(key, position, &target, render))`, `popouts().request_close(&key)`.

mod popout_list;
mod popout_resize_position_context;
mod popout_shell;
mod popover_popout;
mod popover_portal_cleanup;
mod popover_utils;

use crate::floating::{Placement, Rect};
use std::cell::Cell;
use view::prelude::*;

pub use popout_list::Popouts;
pub use popout_resize_position_context::*;
pub use popover_popout::Popout;
pub use popover_portal_cleanup::{schedule_floating_portal_sweep, schedule_popout_portal_cleanup};

/// The key of the popout something stands in.
pub static POPOUT_KEY: Context<Option<Str>> = Context::new(|| None);

/// A key nobody else has.
pub fn next_popout_key() -> Str {
    thread_local! {
        static NEXT: Cell<u32> = const { Cell::new(1) };
    }
    NEXT.replace(NEXT.get() + 1).to_string().into()
}

/// `const {isOpen} = usePopout(uniqueId)`: whether the popout with this `uniqueId` is open.
pub fn use_popout(unique_id: impl Into<Str>) -> bool {
    let id = unique_id.into();
    use_computed(id.clone(), move || crate::state::popouts().is_open(&id))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PopoutAnimation {
    #[default]
    Smooth,
    None,
    ProfileSlide,
    ProfileSlideInverted,
}
impl PopoutAnimation {
    pub(crate) fn is_profile_slide(self) -> bool {
        matches!(self, Self::ProfileSlide | Self::ProfileSlideInverted)
    }
}

/// What `render` is given.
#[derive(Clone, PartialEq)]
pub struct PopoutRender {
    pub popout_key: Str,
    pub on_close: Callback,
}

/// An open popout, or one to be opened: `popouts().open(...)`.
#[derive(Clone)]
pub struct PopoutDefinition {
    pub key: Str,
    /// The popout it is opened from, which stays open.
    pub depends_on: Option<Str>,
    pub position: Placement,
    pub target: HtmlElement,
    /// Stays there, whatever becomes of the target.
    pub frozen_target_rect: Option<Rect>,
    pub render: Callback<PopoutRender, Node>,
    pub z_index_boost: Option<i32>,
    pub should_auto_update: bool,
    pub offset_main_axis: f64,
    pub offset_cross_axis: f64,
    pub ignore_titlebar_boundary: bool,
    pub animation_type: PopoutAnimation,
    pub constrain_height: bool,
    pub container_class: Option<Str>,
    pub on_open: Option<Callback>,
    pub on_close: Option<Callback>,
    /// Answers whether it may close.
    pub on_close_request: Option<Callback<Option<web::Event>, bool>>,
    pub return_focus_ref: Option<ElementRef>,
    pub disable_backdrop: bool,
    pub keep_open_on_target_unmount: bool,
    pub hover_mode: bool,
    pub return_focus_on_close: bool,
    pub on_content_mouse_enter: Option<Callback>,
    pub on_content_mouse_leave: Option<Callback>,
}
impl PopoutDefinition {
    pub fn new(
        key: impl Into<Str>,
        position: Placement,
        target: &HtmlElement,
        render: impl Fn(PopoutRender) -> Node + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            depends_on: None,
            position,
            target: target.clone(),
            frozen_target_rect: None,
            render: Callback::new(render),
            z_index_boost: None,
            should_auto_update: true,
            offset_main_axis: 8.0,
            offset_cross_axis: 0.0,
            ignore_titlebar_boundary: false,
            animation_type: PopoutAnimation::Smooth,
            constrain_height: true,
            container_class: None,
            on_open: None,
            on_close: None,
            on_close_request: None,
            return_focus_ref: None,
            disable_backdrop: false,
            keep_open_on_target_unmount: false,
            hover_mode: false,
            return_focus_on_close: true,
            on_content_mouse_enter: None,
            on_content_mouse_leave: None,
        }
    }
}
