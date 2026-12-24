// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/toast

//! Short messages at the top of the window. `commands::toast_commands` shows one:
//! `toast_commands::success(tr!("Group updated"))`. `<Toasts />` stands once in every window.

#[allow(clippy::module_inception)]
mod toast;
mod toast_anchor;
mod toasts;

pub use crate::state::toast::{ToastProps, ToastType};
pub use toast_anchor::{toast_anchor_bottom, use_toast_anchor};
pub use toasts::Toasts;
