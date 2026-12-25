// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/components/RelayRouteSign.tsx

use crate::relay::state::relay_route::{relay_route, RouteQuality};
use css::RelayConnectionLine as styles;
use state::selected_guild;
use ui_base::tooltip::{Tooltip, TooltipMaxWidth};
use view::prelude::*;

/// Which way Relay reaches the server on screen, for example "Direct connection · 12 ms", in Relay's own words.
#[component]
pub fn RelayRouteSign(class_name: &'static str) -> Node {
    let guild = selected_guild().selected_guild_id();
    use_effect(guild, move || relay_route().watch(guild));
    let Some(line) = relay_route().line() else { return Node::Empty };
    let (class, name) = match line.quality {
        RouteQuality::Good => (styles::good, "good"),
        RouteQuality::Fair => (styles::fair, "fair"),
        RouteQuality::Poor => (styles::poor, "poor"),
        RouteQuality::Unknown => (styles::unknown, "unknown"),
    };
    jsx! {
        <Tooltip text={line.explanation} maxWidth={TooltipMaxWidth::Xl}>
            <div className={cx![class_name, styles::line, class]} style="padding: 5px 12px;" data-flx={format!("relay.route-sign.{name}")}>
                {line.headline}
            </div>
        </Tooltip>
    }
}
