// SPDX-License-Identifier: AGPL-3.0-or-later

//! `features/ui/state`: what the controls remember, of `ui-base` and here.

pub mod context_menu;
pub mod modal;
pub mod settings_sidebar;
pub mod toast;
pub mod unsaved_changes;

pub use settings_sidebar::settings_sidebar;
pub use modal::{modals, ModalRender, ModalType};
pub use toast::{toasts, ToastProps, ToastType};
pub use ui_base::state::*;
pub use unsaved_changes::{unsaved_changes, TabData};
