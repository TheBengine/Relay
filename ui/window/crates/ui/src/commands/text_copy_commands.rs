// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/commands/TextCopyCommands.ts

use super::toast_commands;
use crate::dialogs::alerts::show_generic_error_modal;
use crate::state::toast::{ToastProps, ToastType};
use base::tr;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = r#"
export async function write_clipboard_text(text) {
	if (navigator.clipboard?.writeText) { await navigator.clipboard.writeText(text); return; }
	const textarea = document.createElement('textarea');
	textarea.value = text;
	textarea.style.position = 'fixed';
	textarea.style.opacity = '0';
	document.body.appendChild(textarea);
	textarea.focus();
	textarea.select();
	const success = document.execCommand('copy');
	document.body.removeChild(textarea);
	if (!success) throw new Error('No clipboard API available');
}
"#)]
extern "C" {
    #[wasm_bindgen(catch)]
    pub async fn write_clipboard_text(text: &str) -> Result<(), JsValue>;
}

/// Answers whether it was copied.
pub async fn copy(text: &str, suppress_toast: bool) -> bool {
    let copied = write_clipboard_text(text).await;
    if let Err(error) = &copied {
        web_sys::console::error_2(&"Failed to copy text to clipboard:".into(), error);
    }
    if !suppress_toast {
        if copied.is_ok() {
            toast_commands::create_toast(ToastProps::new(ToastType::Success, tr!("Copied to clipboard")));
        } else {
            show_generic_error_modal(None, tr!("Failed to copy to clipboard"));
        }
    }
    copied.is_ok()
}
