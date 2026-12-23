// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/channel_overview_tab/SettingsControlRow.tsx

use css::ChannelOverviewTab as styles;
use view::prelude::*;

/// The control stands under its name. `data_flx` begins the names of the parts.
#[component]
pub fn SettingsControlRow(label: Str, description: Option<Str>, data_flx: &'static str, children: Node) -> Node {
    let part = |name: &str| format!("{data_flx}.{name}");
    jsx! {
        <div className={cx![styles::settingsControlRow, styles::settingsControlRowStacked]} data-flx={part("row")}>
            <div className={styles::settingsControlText} data-flx={part("text")}>
                <div className={styles::settingsControlTitleRow} data-flx={part("title-row")}>
                    <span className={styles::settingsControlLabel} data-flx={part("label")}>{label}</span>
                </div>
                {description.map(|description| jsx! {
                    <p className={styles::settingsControlDescription} data-flx={part("description")}>{description}</p>
                })}
            </div>
            {children}
        </div>
    }
}
