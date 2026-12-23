// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/AppLayoutTypes.ts

/// The bars Relay can show. Fluxer's others never come up here and are left out:
/// - build environment: Relay is built as `stable`; corrupted installation: Electron only;
/// - terms acceptance, domain moved: not on self-hosted servers;
/// - premium grace period, expired and onboarding, price announcement, legacy price, gifts, visionary MFA: nothing is sold;
/// - desktop download, mobile app: taken out by Relay's patches; desktop notification: Relay shows them itself;
/// - scheduled maintenance (and incidents on the connection bar): Relay names no status page;
/// - unclaimed account, email verification, account limited: Relay reports every account as verified.
///
/// The developer flags that force or hide a bar are left out as well.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum NagbarType {
    Connection,
    InstanceNotice,
    VoiceSessionRestore,
    SoftwareEncoder,
    StreamerMode,
    WindowsFont,
    CustomCssOff,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NagbarState {
    pub kind: NagbarType,
    pub priority: f64,
    pub visible: bool,
    pub dismissible: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct NagbarConditions {
    pub can_show_connection: bool,
    pub can_show_instance_notice: bool,
    pub can_show_voice_session_restore: bool,
    pub can_show_software_encoder: bool,
    pub can_show_streamer_mode: bool,
    pub can_show_windows_font: bool,
    pub can_show_custom_css_off: bool,
}
