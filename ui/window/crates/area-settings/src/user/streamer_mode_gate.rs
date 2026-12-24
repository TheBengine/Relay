// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/streamer_mode/components/StreamerModeGate.tsx

use super::user_settings_modal::select_tab;
use base::tr;
use css::StreamerModeGate as styles;
use icons::{EyeSlashIcon, Weight};
use ui::Button;
use view::prelude::*;

#[component]
pub fn StreamerModeGate() -> Node {
    jsx! {
        <div className={styles::screen} data-flx="streamer-mode.gate.screen">
            <div className={styles::panel} data-flx="streamer-mode.gate.panel">
                <div className={styles::privacyMark} aria-hidden="true" data-flx="streamer-mode.gate.privacy-mark">
                    <EyeSlashIcon weight={Weight::Duotone} className={styles::markIcon} data-flx="streamer-mode.gate.mark-icon" />
                </div>
                <div className={styles::statusPill} data-flx="streamer-mode.gate.status-pill">{tr!("Streaming privacy on")}</div>
                <h3 className={styles::headline} data-flx="streamer-mode.gate.headline">{tr!("Account and security details are hidden")}</h3>
                <p className={styles::supportingText} data-flx="streamer-mode.gate.supporting-text">
                    {tr!("Turn off streaming privacy before viewing sign-in or account security details.")}
                </p>
                <Button fitContent onClick={move || select_tab(("appearance", Some("streamer-mode".into())))}
                    data-flx="streamer-mode.gate.go-to-settings-button">
                    {tr!("Open streaming privacy settings")}
                </Button>
            </div>
        </div>
    }
}
