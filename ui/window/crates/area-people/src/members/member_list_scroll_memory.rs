// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberListScrollMemory.ts

use serde::{Deserialize, Serialize};
use view::prelude::*;

const STORAGE_KEY: &str = "MemberList:reloadScroll";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RememberedScroll {
    identity_key: String,
    scroll_top: f64,
}

fn session_storage() -> Option<web::Storage> {
    dom::window().session_storage().ok()?
}

fn read() -> Option<RememberedScroll> {
    serde_json::from_str(&session_storage()?.get_item(STORAGE_KEY).ok()??).ok()
}

pub fn remember_member_list_scroll(identity_key: &str, scroll_top: f64) {
    let scroll_top = scroll_top.round().max(0.0);
    let text = serde_json::to_string(&RememberedScroll { identity_key: identity_key.into(), scroll_top });
    if let (Some(storage), Ok(text)) = (session_storage(), text) {
        let _ = storage.set_item(STORAGE_KEY, &text);
    }
}

pub fn recall_member_list_scroll(identity_key: &str) -> f64 {
    read().filter(|known| known.identity_key == identity_key).map_or(0.0, |known| known.scroll_top)
}

pub fn forget_member_list_scroll(identity_key: &str) {
    if read().is_some_and(|known| known.identity_key == identity_key) {
        if let Some(storage) = session_storage() {
            let _ = storage.remove_item(STORAGE_KEY);
        }
    }
}
