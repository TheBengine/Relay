// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hooks and small rules that several areas share. `useMergeRefs` is not among
//! them: an element takes any number of `ref={}`, and `Attrs::refer` adds one.

mod shared;
pub mod text_entry_element_policy;
mod use_hover_deferred_ordered_items;
mod use_media_loading;
mod use_near_viewport;
mod use_roving_focus_list;
mod use_viewport_playback;

pub use shared::Shared;
pub use use_hover_deferred_ordered_items::{use_hover_deferred_ordered_items, HoverDeferredOrder};
pub use use_media_loading::{use_media_loading, MediaLoading};
pub use use_near_viewport::{use_near_viewport, NearViewport, NEAR_VIEWPORT_SURFACE};
pub use use_roving_focus_list::{use_roving_focus_list, RovingFocus};
pub use use_viewport_playback::use_viewport_playback;
