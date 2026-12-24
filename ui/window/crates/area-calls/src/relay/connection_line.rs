// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/components/RelayConnectionLine.tsx

use super::call_state::{relay_call_state, RelayLineQuality, RelaySound};
use css::RelayConnectionLine as styles;
use ui_base::tooltip::{Tooltip, TooltipMaxWidth};
use view::prelude::*;

/// How voice travels and how fast, for example "Tailscale · direct · 12 ms", in Relay's own words.
#[component]
pub fn RelayConnectionLine() -> Node {
    let relay = relay_call_state();
    // Without sound the last numbers are old; the panel says it reconnects.
    let Some(line) = relay.connection().filter(|_| relay.in_call() && relay.sound() == RelaySound::Up) else {
        return Node::Empty;
    };
    let (class, name) = match line.quality {
        RelayLineQuality::Good => (styles::good, "good"),
        RelayLineQuality::Fair => (styles::fair, "fair"),
        RelayLineQuality::Poor => (styles::poor, "poor"),
        RelayLineQuality::Unknown => (styles::unknown, "unknown"),
    };
    let text = jsx! {
        <div className={cx![styles::line, class]} role="status" aria-live="polite" data-flx={format!("relay.call.connection-line.{name}")}>
            {line.headline}
        </div>
    };
    if line.explanation.is_empty() {
        return text;
    }
    jsx! { <Tooltip text={line.explanation} maxWidth={TooltipMaxWidth::Xl}>{text}</Tooltip> }
}
