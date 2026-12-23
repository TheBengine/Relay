// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/AppSelectors.ts

//! What can be chosen in the window with a selector.

use super::app_highlights::APP_HIGHLIGHT_ATTRIBUTE;
use base::tr;
use std::cell::RefCell;
use view::prelude::*;
use view::web::Element;

/// Attributes that say something about what they stand on, and what.
pub fn semantic_attributes() -> Vec<(&'static str, Str)> {
    vec![
        ("data-flx-message-id", tr!("The ID of a message.")),
        ("data-flx-message-type", tr!("The type of a message, such as DEFAULT or REPLY.")),
        ("data-flx-channel-id", tr!("The ID of the channel a message is in.")),
        ("data-flx-guild-id", tr!("The ID of the community a message or avatar belongs to.")),
        ("data-flx-author-id", tr!("The user ID of the person who sent a message.")),
        ("data-flx-author-username", tr!("The username of the person who sent a message.")),
        ("data-flx-author-name", tr!("The name shown for the person who sent a message.")),
        ("data-flx-author-self", tr!("Set on messages you sent.")),
        ("data-flx-author-bot", tr!("Set on messages from bots.")),
        ("data-flx-author-webhook", tr!("Set on messages sent by a webhook.")),
        ("data-flx-reply", tr!("Set on messages that reply to another message.")),
        ("data-flx-mentioned", tr!("Set on messages that mention you.")),
        ("data-flx-pinned", tr!("Set on pinned messages.")),
        ("data-flx-edited", tr!("Set on edited messages.")),
        ("data-flx-blocked", tr!("Set on messages from people you blocked.")),
        ("data-flx-system", tr!("Set on messages that Relay sends, such as when someone joins.")),
        ("data-flx-call", tr!("Set on messages about a call.")),
        ("data-flx-compact", tr!("Set on messages while the compact message layout is on.")),
        ("data-flx-grouped", tr!("Set on messages shown under the previous message from the same person.")),
        ("data-flx-action-bar", tr!("Set on messages that can show the bar of message actions.")),
        ("data-flx-action-bar-active", tr!("Set on a message while its bar of message actions is showing.")),
        ("data-flx-action-bar-forced", tr!("Set on a message while its bar of message actions stays open, such as while a menu is open.")),
        ("data-flx-user-id", tr!("The user ID of an avatar.")),
        ("data-flx-user-username", tr!("The username of an avatar.")),
        ("data-flx-user-name", tr!("The name shown for an avatar.")),
        ("data-flx-user-self", tr!("Set on your own avatar.")),
        ("data-flx-user-bot", tr!("Set on the avatars of bots.")),
        ("data-flx-size", tr!("The size of an avatar in pixels.")),
        ("data-flx-status", tr!("The status shown on an avatar, such as online or idle.")),
        ("data-flx-mobile-status", tr!("Set on an avatar when that person is online on a phone.")),
        ("data-flx-typing", tr!("Set on an avatar while that person is typing.")),
        ("data-flx-clickable", tr!("Set on avatars that open a profile when clicked.")),
        ("data-flx-holidays", tr!("Set on the root element during holidays. It lists the holidays.")),
    ]
}

const FLX_SCAN_CACHE_MS: f64 = 5000.0;
pub const SELECTOR_MATCH_LIMIT: usize = 1000;

/// Every `data-flx` in the window now, or a moment ago.
pub fn on_screen_flx_values() -> Vec<String> {
    thread_local!(static SCAN: RefCell<(f64, Vec<String>)> = const { RefCell::new((f64::MIN, Vec::new())) });
    let now = js_sys::Date::now();
    SCAN.with_borrow_mut(|(at, values)| {
        if now - *at >= FLX_SCAN_CACHE_MS {
            let all = dom::document().query_selector_all("[data-flx]");
            let all = all.iter().flat_map(|all| (0..all.length()).filter_map(|at| all.get(at)));
            let all = all.filter_map(|node| node.unchecked_into::<Element>().get_attribute("data-flx"));
            *values = all.filter(|value| !value.is_empty()).collect();
            values.sort();
            values.dedup();
            *at = now;
        }
        values.clone()
    })
}

pub struct SelectorMatches {
    pub elements: Vec<Element>,
    pub over_limit: bool,
}

/// What the selector finds outside the editor; `None` when it is no selector.
pub fn find_selector_matches(selector: &str) -> Option<SelectorMatches> {
    let list = dom::document().query_selector_all(selector).ok()?;
    let ignored = format!("[data-quick-css-panel], [{APP_HIGHLIGHT_ATTRIBUTE}]");
    let mut elements = Vec::new();
    for node in (0..list.length()).filter_map(|at| list.get(at)) {
        let element: Element = node.unchecked_into();
        if element.closest(&ignored).ok().flatten().is_some() {
            continue;
        }
        if elements.len() == SELECTOR_MATCH_LIMIT {
            return Some(SelectorMatches { elements, over_limit: true });
        }
        elements.push(element);
    }
    Some(SelectorMatches { elements, over_limit: false })
}
pub fn describe_selector_matches(matches: &SelectorMatches) -> Str {
    if matches.over_limit {
        return tr!("More than {limit} elements match", limit = "1,000");
    }
    tr!(
        "{count, plural, =0 {Matches nothing in the app right now} one {Matches # element in the app right now} other {Matches # elements in the app right now}}",
        count = matches.elements.len()
    )
}
