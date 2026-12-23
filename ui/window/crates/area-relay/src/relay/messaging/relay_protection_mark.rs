// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/messaging/RelayProtectionMark.tsx

use base::tr;
use css::RelayMessaging as styles;
use icons::{ClockCounterClockwiseIcon, LockSimpleOpenIcon, WarningCircleIcon, Weight};
use state::relay::relay_messaging::{relay_messaging, Level};
use state::Message;
use std::rc::Rc;
use ui_base::tooltip::{Tooltip, TooltipMaxWidth};
use view::prelude::*;

fn unavailable(reason: Option<&Str>) -> Str {
    tr!("Cannot decrypt this message: {reason}", reason = reason.map_or("", Str::as_str))
}

/// Beside a message's time, when Relay did not protect it the usual way. Encrypted messages show nothing.
#[component]
pub fn RelayProtectionMark(message: Rc<Message>) -> Node {
    let Some(mark) = message.relay.as_ref().filter(|mark| mark.protection != "protected") else { return Node::Empty };
    let (text, icon) = match mark.protection.as_str() {
        "legacy" => {
            let protection = message.guild_id.and_then(|guild| relay_messaging().protection_of(guild));
            let text = if protection.is_some_and(|protection| protection.level == Level::Open) {
                tr!("Not end-to-end encrypted. This community runs without end-to-end encryption. The server host can read this message.")
            } else {
                tr!("Legacy message · Not end-to-end encrypted. This older message was stored without end-to-end encryption. The server could read its content.")
            };
            (text, jsx! { <LockSimpleOpenIcon weight={Weight::Bold} className={styles::markIcon} aria-hidden="true" /> })
        }
        "recovered" => (
            tr!("Recovered from your encrypted backup."),
            jsx! { <ClockCounterClockwiseIcon weight={Weight::Bold} className={styles::markIcon} aria-hidden="true" /> },
        ),
        _ => (
            unavailable(mark.reason.value()),
            jsx! { <WarningCircleIcon weight={Weight::Bold} className={styles::markDanger} aria-hidden="true" /> },
        ),
    };
    jsx! {
        <Tooltip text={text.clone()} maxWidth={TooltipMaxWidth::Xl}>
            <span className={styles::mark} role="img" aria-label={text} data-flx="relay.messaging.protection-mark">{icon}</span>
        </Tooltip>
    }
}

/// Instead of the text of a message this device cannot decrypt.
#[component]
pub fn RelayUnavailableBody(message: Rc<Message>, inline: bool) -> Node {
    let Some(mark) = message.relay.as_ref().filter(|mark| mark.protection == "unavailable" && message.content.is_empty()) else {
        return Node::Empty;
    };
    let text = unavailable(mark.reason.value());
    if inline {
        jsx! { <span className={styles::unavailableBody} data-flx="relay.messaging.unavailable-body">{text}</span> }
    } else {
        jsx! { <div className={styles::unavailableBody} data-flx="relay.messaging.unavailable-body">{text}</div> }
    }
}
