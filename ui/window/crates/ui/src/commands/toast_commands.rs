// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/commands/ToastCommands.ts

//! `toast_commands::brief_success(tr!("Group updated"))`. All but `destroy_toast` answer the id.

use crate::state::toast::{toasts, ToastProps, ToastType};
use view::Str;

pub fn create_toast(data: ToastProps) -> Str {
    toasts().create_toast(data)
}

pub fn destroy_toast(id: &str) {
    toasts().destroy_toast(id);
}

/// Three seconds: the source's `ToastCommands.success(..)`.
pub fn success(message: impl Into<Str>) -> Str {
    toasts().success(message)
}

/// As short as they get: the source's `createToast({type: 'success', ..})`, which most use.
pub fn brief_success(message: impl Into<Str>) -> Str {
    create_toast(ToastProps::new(ToastType::Success, message.into()))
}

pub fn brief_error(message: impl Into<Str>) -> Str {
    create_toast(ToastProps::new(ToastType::Error, message.into()))
}

/// Five seconds: the source's `ToastCommands.error(..)`.
pub fn error(message: impl Into<Str>) -> Str {
    toasts().error(message)
}
