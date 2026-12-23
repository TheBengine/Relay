// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/HistoryBootstrap.ts

use crate::utils::get_current_path;
use view::dom;
use wasm_bindgen::JsValue;

const SYNTHETIC: &str = "__fluxer_synth";

/// The pages "above" an address, outermost first.
pub(crate) fn derive_path_stack(path: &str) -> Vec<String> {
    let path = path.split(['?', '#']).next().unwrap_or("");
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    let (Some("channels"), Some(root)) = (segments.next(), segments.next()) else { return Vec::new() };
    let mut stack = Vec::new();
    if ["@me", "@favorites", "@explore", "@discover"].contains(&root) {
        if root != "@me" {
            stack.push("/channels/@me".to_string());
        }
    } else if root.starts_with('@') {
        return stack;
    }
    if segments.next().is_some() {
        stack.push(format!("/channels/{root}"));
    }
    stack
}

/// A window opened deep inside gets the page above it to go back to.
pub fn bootstrap_synthetic_history() {
    let Ok(history) = dom::window().history() else { return };
    let state = history.state().unwrap_or(JsValue::NULL);
    let synthetic = js_sys::Reflect::get(&state, &SYNTHETIC.into()).is_ok_and(|flag| flag == JsValue::TRUE);
    if synthetic || history.length().is_ok_and(|n| n > 1) {
        return;
    }
    let path = get_current_path();
    let parents = derive_path_stack(&path);
    if parents.is_empty() {
        return;
    }
    for (depth, parent) in parents.iter().enumerate() {
        let state = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&state, &SYNTHETIC.into(), &JsValue::TRUE);
        let _ = js_sys::Reflect::set(&state, &"depth".into(), &(depth as f64).into());
        let _ = match depth {
            0 => history.replace_state_with_url(&state, "", Some(parent)),
            _ => history.push_state_with_url(&state, "", Some(parent)),
        };
    }
    let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&path));
}

#[cfg(test)]
mod tests {
    #[test]
    fn stacks() {
        let of = |path| super::derive_path_stack(path).join(" ");
        assert_eq!(of("/channels/@me"), "");
        assert_eq!(of("/channels/@me/5?x"), "/channels/@me");
        assert_eq!(of("/channels/@favorites"), "/channels/@me");
        assert_eq!(of("/channels/@favorites/5"), "/channels/@me /channels/@favorites");
        assert_eq!(of("/channels/7/5/9"), "/channels/7");
        assert_eq!(of("/channels/7"), "");
        assert_eq!(of("/channels/@premium/5"), "");
        assert_eq!(of("/login"), "");
    }
}
