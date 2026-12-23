// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/AppLayoutHooks.ts

// Without `useAppLayoutState`: Relay is never a web app installed from the browser.

use super::app_layout_types::{NagbarConditions, NagbarState, NagbarType};
use super::instance_notice_state::{use_instance_notice_refresh, use_visible_instance_notice};
use super::voice_session_restore_nagbar::is_direct_call_channel;
use crate::awaiting::user_area::{
    clear_voice_snapshot, client_reconnecting, current_user, software_encoder_warning,
    streamer_mode_shows_bar, voice_connecting, voice_snapshot, voice_snapshot_read, windows_font_settled, VoiceSnapshot,
};
use crate::hooks::use_native_platform::{guess_platform, NativePlatform};
use state::slots::{ACTIVE_CALL, VOICE_CONNECTION};
use state::Channel;
use view::prelude::*;

/// `WINDOWS_FONT_CHANGED_AT_MS` of features/theme/state/WindowsFont.ts: 2026-10-10T00:00:00Z
const WINDOWS_FONT_CHANGED_AT_MS: f64 = 1_791_590_400_000.0;

fn sorted_by_priority(mut nagbars: Vec<NagbarState>) -> Vec<NagbarState> {
    nagbars.sort_by(|a, b| a.priority.total_cmp(&b.priority));
    nagbars
}

/// One bar that stays until its reason is gone, and one that can be closed.
fn select_visible_nagbars(nagbars: impl IntoIterator<Item = NagbarState>) -> Vec<NagbarState> {
    let visible = sorted_by_priority(nagbars.into_iter().filter(|nagbar| nagbar.visible).collect());
    let first = |dismissible: bool| visible.iter().copied().find(|nagbar| nagbar.dismissible == dismissible);
    sorted_by_priority(first(false).into_iter().chain(first(true)).collect())
}

/// `getVoiceSessionRestoreSnapshotKey` of features/voice/utils/VoiceSessionRestoreUtils.ts
fn snapshot_key(snapshot: &VoiceSnapshot) -> String {
    format!("{}:{}:{}", snapshot.user, snapshot.channel, snapshot.updated_at)
}
/// `isRestorableVoiceChannelType` of the same file
fn is_restorable(channel: &Channel) -> bool {
    channel.is_voice_like() || is_direct_call_channel(channel)
}

/// Only a voice session that was there when the window opened is offered, not the one that just ended.
fn use_can_show_voice_session_restore() -> bool {
    let startup_key = use_state(|| None::<Option<String>>);
    let user = host::session::session().user_id();
    let hydrated = voice_snapshot_read();
    let snapshot = voice_snapshot(user);
    let key = snapshot.as_ref().map(snapshot_key);
    let channel = snapshot.as_ref().and_then(|snapshot| state::channels().get_channel(snapshot.channel));
    use_effect((user, hydrated, key.clone(), startup_key.with(Option::is_some)), with!((key) move || {
        if hydrated && user.is_some() && startup_key.with(Option::is_none) {
            startup_key.set(Some(key));
        }
    }));
    let restorable = channel.as_deref().is_some_and(is_restorable);
    use_effect((user, hydrated, key.clone(), restorable), with!((key) move || {
        if hydrated && user.is_some() && key.is_some() && !restorable {
            clear_voice_snapshot();
            startup_key.set(Some(None));
        }
    }));
    let Some(channel) = channel else { return false };
    host::gateway::connection().ready.get()
        && hydrated
        && user.is_some()
        && !VOICE_CONNECTION.call(()).connected
        && !voice_connecting()
        && restorable
        && (!is_direct_call_channel(&channel) || ACTIVE_CALL.call(channel.id))
        && startup_key.with(|startup| startup.as_ref() == Some(&key))
}

pub fn use_nagbar_conditions() -> NagbarConditions {
    use_instance_notice_refresh();
    NagbarConditions {
        can_show_instance_notice: use_visible_instance_notice().is_some(),
        can_show_voice_session_restore: use_can_show_voice_session_restore(),
        can_show_connection: client_reconnecting(),
        can_show_software_encoder: software_encoder_warning().is_some(),
        can_show_streamer_mode: streamer_mode_shows_bar(),
        can_show_windows_font: guess_platform() == NativePlatform::Windows
            && current_user().is_some_and(|user| user.created_at() < WINDOWS_FONT_CHANGED_AT_MS)
            && !windows_font_settled(),
        can_show_custom_css_off: ui_base::theme::custom_css_off().get(),
    }
}

pub fn active_nagbars(conditions: &NagbarConditions) -> Vec<NagbarState> {
    let bar = |kind, priority, visible, dismissible| NagbarState { kind, priority, visible, dismissible };
    select_visible_nagbars([
        bar(NagbarType::Connection, -100.0, conditions.can_show_connection, false),
        bar(NagbarType::InstanceNotice, -1.5, conditions.can_show_instance_notice, true),
        bar(NagbarType::VoiceSessionRestore, -3.5, conditions.can_show_voice_session_restore, true),
        bar(NagbarType::SoftwareEncoder, -2.0, conditions.can_show_software_encoder, true),
        bar(NagbarType::StreamerMode, -2.5, conditions.can_show_streamer_mode, true),
        bar(NagbarType::WindowsFont, 4.5, conditions.can_show_windows_font, true),
        bar(NagbarType::CustomCssOff, -2.75, conditions.can_show_custom_css_off, false),
    ])
}

/// The bars to show now, in order.
pub fn use_active_nagbars() -> Vec<NagbarState> {
    active_nagbars(&use_nagbar_conditions())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(conditions: NagbarConditions) -> Vec<NagbarType> {
        active_nagbars(&conditions).iter().map(|nagbar| nagbar.kind).collect()
    }

    #[test]
    fn nothing_to_say() {
        assert!(shown(NagbarConditions::default()).is_empty());
    }

    #[test]
    fn one_of_each_sort_in_order_of_priority() {
        let all = NagbarConditions {
            can_show_connection: true,
            can_show_instance_notice: true,
            can_show_voice_session_restore: true,
            can_show_software_encoder: true,
            can_show_streamer_mode: true,
            can_show_windows_font: true,
            can_show_custom_css_off: true,
        };
        assert_eq!(shown(all), [NagbarType::Connection, NagbarType::VoiceSessionRestore]);
        let online = NagbarConditions { can_show_connection: false, ..all };
        assert_eq!(shown(online), [NagbarType::VoiceSessionRestore, NagbarType::CustomCssOff]);
        let not_restoring = NagbarConditions { can_show_voice_session_restore: false, ..online };
        assert_eq!(shown(not_restoring), [NagbarType::CustomCssOff, NagbarType::StreamerMode]);
    }

    #[test]
    fn dismissible_bars_wait_for_each_other() {
        let two = NagbarConditions { can_show_windows_font: true, can_show_instance_notice: true, ..Default::default() };
        assert_eq!(shown(two), [NagbarType::InstanceNotice]);
        assert_eq!(shown(NagbarConditions { can_show_instance_notice: false, ..two }), [NagbarType::WindowsFont]);
    }
}
