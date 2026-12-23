// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/streamer_mode/state/StreamerMode.ts

//! Hides what an audience should not see. Whether a program is recording the screen only Fluxer's desktop app can tell,
//! so it is never switched on by itself here.

use rx::{batch, Obs};

pub struct StreamerModeStore {
    manual_enabled: Obs<bool>,
    auto_enable: Obs<bool>,
    hide_personal_information: Obs<bool>,
    hide_invite_links: Obs<bool>,
    disable_sounds: Obs<bool>,
    disable_notifications: Obs<bool>,
    auto_detected_capture_app: Obs<bool>,
    nagbar_dismissed: Obs<bool>,
}

impl Default for StreamerModeStore {
    fn default() -> Self {
        Self {
            manual_enabled: Obs::new(false),
            auto_enable: Obs::new(true),
            hide_personal_information: Obs::new(true),
            hide_invite_links: Obs::new(true),
            disable_sounds: Obs::new(true),
            disable_notifications: Obs::new(true),
            auto_detected_capture_app: Obs::new(false),
            nagbar_dismissed: Obs::new(false),
        }
    }
}

macro_rules! values {
    ($($get:ident $set:ident)*) => {$(
        pub fn $get(&self) -> bool {
            self.$get.get()
        }
        pub fn $set(&self, enabled: bool) {
            self.$get.set(enabled);
        }
    )*};
}

impl StreamerModeStore {
    values! {
        hide_personal_information set_hide_personal_information
        hide_invite_links set_hide_invite_links
        disable_sounds set_disable_sounds
        disable_notifications set_disable_notifications
    }

    pub fn manual_enabled(&self) -> bool {
        self.manual_enabled.get()
    }
    pub fn auto_enable(&self) -> bool {
        self.auto_enable.get()
    }
    pub fn auto_detected_capture_app(&self) -> bool {
        self.auto_detected_capture_app.get()
    }
    pub fn nagbar_dismissed(&self) -> bool {
        self.nagbar_dismissed.get()
    }

    pub fn enabled(&self) -> bool {
        self.manual_enabled.get() || (self.auto_enable.get() && self.auto_detected_capture_app.get())
    }
    pub fn should_hide_personal_information(&self) -> bool {
        self.enabled() && self.hide_personal_information.get()
    }
    pub fn should_truncate_usernames(&self) -> bool {
        self.should_hide_personal_information()
    }
    pub fn should_hide_invite_links(&self) -> bool {
        self.enabled() && self.hide_invite_links.get()
    }
    pub fn should_disable_sounds(&self) -> bool {
        self.enabled() && self.disable_sounds.get()
    }
    pub fn should_disable_notifications(&self) -> bool {
        self.enabled() && self.disable_notifications.get()
    }
    pub fn should_show_nagbar(&self) -> bool {
        self.enabled() && !self.nagbar_dismissed.get()
    }

    pub fn set_manual_enabled(&self, enabled: bool) {
        batch(|| {
            self.manual_enabled.set(enabled);
            self.nagbar_dismissed.set(false);
        });
    }
    pub fn set_auto_enable(&self, enabled: bool) {
        batch(|| {
            self.auto_enable.set(enabled);
            self.nagbar_dismissed.set(false);
        });
    }
    pub fn disable(&self) {
        batch(|| {
            self.manual_enabled.set(false);
            self.auto_enable.set(false);
            self.auto_detected_capture_app.set(false);
            self.nagbar_dismissed.set(false);
        });
    }
    pub fn dismiss_nagbar(&self) {
        self.nagbar_dismissed.set(true);
    }
}

rx::store!(pub fn streamer_mode() -> StreamerModeStore = StreamerModeStore::default(););

pub fn start() {
    let store = streamer_mode();
    host::storage::persist("StreamerMode")
        .field("manualEnabled", &store.manual_enabled)
        .field("autoEnable", &store.auto_enable)
        .field("hidePersonalInformation", &store.hide_personal_information)
        .field("hideInviteLinks", &store.hide_invite_links)
        .field("disableSounds", &store.disable_sounds)
        .field("disableNotifications", &store.disable_notifications)
        .field("nagbarDismissed", &store.nagbar_dismissed)
        .sync_across_tabs()
        .start();
}
