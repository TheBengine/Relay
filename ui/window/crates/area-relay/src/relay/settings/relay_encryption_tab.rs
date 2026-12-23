// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/RelayEncryptionTab.tsx

//! The Encryption page. It can be opened at one part: `relay-e2ee-people`, `relay-e2ee-devices`, `relay-e2ee-backup`.

use super::encryption::advanced_section::AdvancedSection;
use super::encryption::backup_section::BackupSection;
use super::encryption::encryption_sections::{OwnCodeSection, PeopleSection, ProtectionSection, SummarySection};
use crate::relay::components::relay_controls::{said, Note};
use crate::relay::state::relay_encryption::relay_encryption;
use host::relay;
use ui::dialogs::shared::{SettingsTabContainer, SettingsTabContent};
use ui::warning_alert::WarningAlert;
use view::prelude::*;

#[component]
pub fn RelayEncryptionTab(initial_subtab: Option<Str>) -> Node {
    let show_own_code = use_state(|| false);
    let e2ee = relay_encryption();
    use_effect((), move || {
        e2ee.open();
        move || e2ee.close()
    });
    let status = e2ee.status();
    use_effect((initial_subtab.clone(), status.clone()), with!((initial_subtab) move || {
        let Some(id) = initial_subtab else { return };
        std::mem::forget(Frame::next(move |_| {
            if let Some(part) = web::window().and_then(|window| window.document()).and_then(|page| page.get_element_by_id(&id)) {
                part.scroll_into_view_with_bool(true);
            }
        }));
    }));
    if !relay::is_connected() {
        return super::not_connected("Encryption settings are not available");
    }
    let Some(status) = status else { return jsx! { <SettingsTabContainer /> } };
    let heading = jsx! { <Note>{status.heading.clone()}</Note> };
    if !status.connected {
        return jsx! {
            <SettingsTabContainer>
                <SettingsTabContent>
                    {heading}
                    <WarningAlert title={said("Connect to check your devices")}>
                        {said("Join a community to confirm people and devices. You can still open a saved history backup below.")}
                    </WarningAlert>
                    <BackupSection defaultExpanded />
                </SettingsTabContent>
            </SettingsTabContainer>
        };
    }
    let at_backup = initial_subtab.is_some_and(|part| part == "relay-e2ee-backup");
    jsx! {
        <SettingsTabContainer>
            <SettingsTabContent>
                {heading}
                {status.open_mode.then(|| jsx! { <ProtectionSection /> })}
                <SummarySection onShowOwnCode={move || show_own_code.set(true)} />
                {(!status.open_mode).then(|| jsx! { <ProtectionSection /> })}
                <PeopleSection />
                <OwnCodeSection key={show_own_code.get().to_string()} open={show_own_code.get()} />
                <BackupSection defaultExpanded={at_backup} />
                <AdvancedSection />
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
