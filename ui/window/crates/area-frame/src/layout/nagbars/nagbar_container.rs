// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/NagbarContainer.tsx

use super::app_layout_types::{NagbarState, NagbarType};
use super::connection_nagbar::ConnectionNagbar;
use super::custom_css_off_nagbar::CustomCssOffNagbar;
use super::instance_notice_nagbar::InstanceNoticeNagbar;
use super::software_encoder_nagbar::SoftwareEncoderNagbar;
use super::streamer_mode_nagbar::StreamerModeNagbar;
use super::voice_session_restore_nagbar::VoiceSessionRestoreNagbar;
use super::windows_font_nagbar::WindowsFontNagbar;
use css::NagbarContainer as styles;
use view::prelude::*;

#[component]
pub fn NagbarContainer(nagbars: Vec<NagbarState>) -> Node {
    if nagbars.is_empty() {
        return Node::Empty;
    }
    let bar = |nagbar: &NagbarState| match nagbar.kind {
        NagbarType::Connection => jsx! { <ConnectionNagbar key="connection" /> },
        NagbarType::InstanceNotice => jsx! { <InstanceNoticeNagbar key="instance-notice" /> },
        NagbarType::VoiceSessionRestore => jsx! { <VoiceSessionRestoreNagbar key="voice-session-restore" /> },
        NagbarType::SoftwareEncoder => jsx! { <SoftwareEncoderNagbar key="software-encoder" /> },
        NagbarType::StreamerMode => jsx! { <StreamerModeNagbar key="streamer-mode" /> },
        NagbarType::WindowsFont => jsx! { <WindowsFontNagbar key="windows-font" /> },
        NagbarType::CustomCssOff => jsx! { <CustomCssOffNagbar key="custom-css-off" /> },
    };
    jsx! {
        <div className={styles::container} data-flx="app.app-layout.nagbar-container.container">
            {nagbars.iter().map(bar).collect::<Vec<_>>()}
        </div>
    }
}
