// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs

//! Windows over the page:
//!
//! ```ignore
//! use ui::dialogs::modal;
//! <modal::Root size={ModalSize::Small} centered data-flx="x.root">
//!     <modal::Header title="Delete it?" />
//!     <modal::Content><modal::ContentLayout>...</modal::ContentLayout></modal::Content>
//!     <modal::Footer>...</modal::Footer>
//! </modal::Root>
//! ```
//! `commands::modal_commands::push(|| jsx! { <ThatModal/> })` opens one.

/// `app/components/dialogs/components`: what the settings windows share.
pub mod components;
pub mod alerts;
mod confirm_modal;
pub mod modal;
mod modal_motion;
mod modal_stack;
pub mod shared;
mod use_modal_back_handler;
mod use_modal_resize_pin;

pub use confirm_modal::{ConfirmChoice, ConfirmModal};
pub use modal_motion::{ModalBackdropTone, ModalTransitionPreset};
pub use modal_stack::ModalStack;
pub use crate::utils::modal_utils::ModalSize;
