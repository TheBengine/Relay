// SPDX-License-Identifier: AGPL-3.0-or-later

//! `features/ui/state`: what the controls remember, of `ui-base` and here.

pub mod context_menu;
pub mod layer_manager;
pub mod modal;
pub mod overlay_stack;
pub mod settings_sidebar;
pub mod unsaved_changes;

pub mod toast;

pub use settings_sidebar::settings_sidebar;
pub use layer_manager::{layer_manager, LayerType};
pub use modal::{modals, ModalRender, ModalType};
pub use toast::{toasts, ToastProps, ToastType};
pub use ui_base::state::*;
pub use unsaved_changes::{unsaved_changes, TabData};
