// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/commands/ToastCommands.ts

//! `toast_commands::success(tr!("Group updated"))`. All but `destroy_toast` answer the id.

use crate::state::toast::{toasts, ToastProps};
use view::Str;

pub fn create_toast(data: ToastProps) -> Str {
    toasts().create_toast(data)
}

pub fn destroy_toast(id: &str) {
    toasts().destroy_toast(id);
}

pub fn success(message: impl Into<Str>) -> Str {
    toasts().success(message)
}

pub fn error(message: impl Into<Str>) -> Str {
    toasts().error(message)
}
