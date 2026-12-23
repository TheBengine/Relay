// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/skeleton/AuthShellHint.ts: `useAuthShellHintCapture`

//! How large the card of the sign-in page became, so that the grey card at the next start is as large.
//! A script in the page reads it (`scripts/page.py`).

use host::storage::{keys, raw};
use serde_json::{json, Map, Value};
use std::cell::Cell;
use ui_base::theme::rem_from_px::rem_scale;
use view::prelude::*;

const VERSION: u32 = 2;
const MAX_CATEGORIES: usize = 12;
const MAX_MEASURED_PX: f64 = 4000.0;
const SETTLE_MS: i32 = 400;
const LOADING: &str = "[data-flx=\"auth.flow.auth-loading-state.loading-container\"],[data-flx^=\"auth.flow.auth-shell-loading-state.\"]";

/// Which of the pages without an account it is; each has a card of its own size.
fn category(pathname: &str) -> Option<String> {
    let mut parts = pathname.split('/').skip(1);
    let (first, second, third) = (parts.next().unwrap_or_default(), parts.next(), parts.next());
    match (first, second) {
        ("register", None) => Some("register".into()),
        ("channels", Some("@start" | "@checkout")) => None,
        ("" | "app" | "login" | "bookmarks" | "mentions" | "notifications" | "you", None) | ("channels", Some(_)) => Some("login".into()),
        ("invite" | "gift" | "theme", Some(_)) if third == Some("login") => Some(format!("{first}-login")),
        ("invite" | "gift" | "theme", Some(_)) if third.is_none_or(str::is_empty) => Some(first.into()),
        ("forgot" | "reset" | "verify" | "authorize-ip" | "wasntme", _) => Some(first.into()),
        _ => None,
    }
}

fn record(category: &str, width: f64, height: f64, is_split: bool) {
    let now = base::time::now();
    let kept = raw::get(keys::AUTH_SHELL_HINT).and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let kept = kept.filter(|kept| kept["v"] == VERSION).and_then(|kept| kept["c"].as_object().cloned()).unwrap_or_default();
    let mut entries: Vec<(String, Value)> = kept.into_iter().filter(|(name, _)| name != category).collect();
    let px = |size: f64| size.round().clamp(0.0, MAX_MEASURED_PX) as u32;
    entries.push((
        category.to_string(),
        json!({"t": now, "mo": 0, "k": "card", "h": px(height), "w": px(width), "s": u32::from(is_split)}),
    ));
    let at = |entry: &Value| entry["t"].as_f64().unwrap_or(0.0);
    entries.sort_by(|(_, left), (_, right)| at(right).total_cmp(&at(left)));
    entries.truncate(MAX_CATEGORIES);
    let entries: Map<String, Value> = entries.into_iter().collect();
    raw::set(keys::AUTH_SHELL_HINT, Some(&json!({"v": VERSION, "c": entries}).to_string()));
}

/// Measures the card once it has been the same for a moment and waits for nothing.
pub fn use_auth_shell_hint_capture(has_brand: bool) {
    use_effect(has_brand, move || {
        let (seen, is_done) = (Cell::new((0, 0)), Cell::new(false));
        Timer::every(SETTLE_MS, move || {
            let document = dom::document();
            let card = document.query_selector("flx-auth-card-surface").ok().flatten();
            let card = card.and_then(|card| card.dyn_into::<HtmlElement>().ok());
            let Some(card) = card.filter(|_| !is_done.get()) else { return };
            let size = (card.offset_width(), card.offset_height());
            let is_loading = card.query_selector(LOADING).ok().flatten().is_some();
            if seen.replace(size) != size || size.1 <= 0 || is_loading {
                return;
            }
            is_done.set(true);
            let window = dom::window();
            let is_wide = window.match_media("(min-width: 55rem)").ok().flatten().is_some_and(|query| query.matches());
            let scale = rem_scale(&document);
            if let Some(category) = window.location().pathname().ok().and_then(|path| category(&path)) {
                record(&category, f64::from(size.0) / scale, f64::from(size.1) / scale, has_brand && is_wide);
            }
        })
    });
}

#[cfg(test)]
mod tests {
    use super::category;

    #[test]
    fn pages_have_their_cards() {
        assert_eq!(category("/").as_deref(), Some("login"));
        assert_eq!(category("/channels/@me").as_deref(), Some("login"));
        assert_eq!(category("/channels/@start"), None);
        assert_eq!(category("/invite/abc").as_deref(), Some("invite"));
        assert_eq!(category("/invite/abc/login").as_deref(), Some("invite-login"));
        assert_eq!(category("/register").as_deref(), Some("register"));
        assert_eq!(category("/oauth2/authorize"), None);
    }
}
