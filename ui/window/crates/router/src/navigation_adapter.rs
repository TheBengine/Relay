// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/components/router/NavigationAdapter.ts

use crate::bootstrap::derive_path_stack;
use crate::browser_navigation::browser_navigation;
use crate::utils::get_current_path;
use view::dom;
use wasm_bindgen::JsValue;

fn can_go_back() -> bool {
    browser_navigation()
        .and_then(|n| n.can_go_back())
        .unwrap_or_else(|| dom::window().history().and_then(|h| h.length()).is_ok_and(|n| n > 1))
}

pub fn go_back_or(fallback: &str) {
    let Ok(history) = dom::window().history() else { return };
    if can_go_back() {
        let _ = history.back();
        return;
    }
    let current = get_current_path();
    let above = derive_path_stack(&current).pop();
    let target = if fallback.is_empty() { above.as_deref().unwrap_or("/") } else { fallback };
    if target == current {
        return;
    }
    let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(target));
    let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&current));
    let _ = history.back();
}
