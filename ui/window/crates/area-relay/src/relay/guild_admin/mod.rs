// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod relay_kind_mark;
mod relay_reports_tab;

use crate::relay::settings::relay_panel::RelayPanel;
use base::Id;
use view::prelude::*;

/// The pages of a community's settings that only Relay has, as RelaySettingsTabs.ts lists them.
pub fn settings_tab(tab: &'static str, guild: Id) -> Node {
    match tab.strip_prefix("relay_") {
        Some("reports") => jsx! { <relay_reports_tab::RelayReportsTab guild={guild} /> },
        Some(panel) => jsx! { <RelayPanel key={tab} panel={panel} guildId={guild} tabId={tab} /> },
        // Not a tab: what Relay adds to "Invites".
        None if tab == "invites" => jsx! { <RelayPanel panel={tab} guildId={guild} tabId={tab} /> },
        None => Node::default(),
    }
}
