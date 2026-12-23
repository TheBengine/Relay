// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/people/RelayNotifications.ts

//! The window decides when to notify; Relay's core shows it in Windows and tells of a click.

use base::Str;
use host::listeners::Subscription;
use host::relay;
use serde::Deserialize;
use serde_json::json;

/// Its id, or `None` when Relay could not show it.
pub async fn show(title: &str, body: &str, url: Option<&str>) -> Option<Str> {
    #[derive(Deserialize)]
    struct Shown {
        id: Str,
    }
    relay::invoke::<Shown>("people.notify", &json!({"title": title, "body": body, "url": url})).await.ok().map(|shown| shown.id)
}

/// Calls `open` with the page address of each clicked notification.
pub fn on_click(open: impl Fn(Option<&str>) + 'static) -> Subscription {
    relay::on_topic("people", move |value| {
        if let Some(click) = value.get("notification_click").filter(|click| click.is_object()) {
            open(click.get("url").and_then(|url| url.as_str()));
        }
    })
}
