// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/PrivacyPreferences.ts

use base::Id;
use host::synced::preferences::PrivacyPreferences;
use host::synced::{field, synced_field};
use rx::Obs;

const SHOW_ACTIVE_NOW_DEFAULT: bool = true;
/// 2026-06-04T16:10:00Z
const PREUPLOAD_MESSAGE_ATTACHMENTS_DEFAULT_ON_AFTER_MS: f64 = 1_780_589_400_000.0;

pub struct PrivacyPreferencesStore {
    disable_stream_previews: Obs<bool>,
    show_active_now: Obs<bool>,
    preupload_message_attachments: Obs<Option<bool>>,
}
impl Default for PrivacyPreferencesStore {
    fn default() -> Self {
        Self {
            disable_stream_previews: Obs::new(false),
            show_active_now: Obs::new(SHOW_ACTIVE_NOW_DEFAULT),
            preupload_message_attachments: Obs::new(None),
        }
    }
}

rx::store!(pub fn privacy_preferences() -> PrivacyPreferencesStore = PrivacyPreferencesStore::default(););

fn get_preupload_message_attachments_default_for_user_id(user_id: Option<Id>) -> bool {
    user_id.is_some_and(|id| id.timestamp() >= PREUPLOAD_MESSAGE_ATTACHMENTS_DEFAULT_ON_AFTER_MS)
}

fn preupload_default() -> bool {
    get_preupload_message_attachments_default_for_user_id(crate::users().current_user_id())
}

impl PrivacyPreferencesStore {
    pub fn disable_stream_previews(&self) -> bool {
        self.disable_stream_previews.get()
    }
    pub fn show_active_now(&self) -> bool {
        self.show_active_now.get()
    }
    pub fn get_disable_stream_previews(&self) -> bool {
        self.disable_stream_previews.get()
    }
    pub fn get_show_active_now(&self) -> bool {
        self.show_active_now.get()
    }
    pub fn get_preupload_message_attachments(&self) -> bool {
        self.preupload_message_attachments.get().unwrap_or_else(preupload_default)
    }
    pub fn set_disable_stream_previews(&self, value: bool) {
        self.disable_stream_previews.set(value);
    }
    pub fn set_show_active_now(&self, value: bool) {
        self.show_active_now.set(value);
    }
    pub fn set_preupload_message_attachments(&self, value: bool) {
        self.preupload_message_attachments.set((value != preupload_default()).then_some(value));
    }

    fn to_message(&self) -> PrivacyPreferences {
        let (show, preupload) = (self.show_active_now.get(), self.preupload_message_attachments.get());
        PrivacyPreferences {
            disable_stream_previews: self.disable_stream_previews.get(),
            show_active_now: (show != SHOW_ACTIVE_NOW_DEFAULT).then_some(show),
            preupload_message_attachments: preupload.filter(|preupload| *preupload != preupload_default()),
            ..Default::default()
        }
    }
    fn apply_message(&self, message: &PrivacyPreferences) {
        self.disable_stream_previews.set(message.disable_stream_previews);
        if let Some(show) = message.show_active_now {
            self.show_active_now.set(show);
        }
        self.preupload_message_attachments.set(message.preupload_message_attachments);
    }
}

pub fn start() {
    synced_field(field::PRIVACY, privacy_preferences(), PrivacyPreferencesStore::to_message, PrivacyPreferencesStore::apply_message).start();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_the_same_message() {
        for preupload in [None, Some(true)] {
            let message = PrivacyPreferences {
                disable_stream_previews: true,
                show_active_now: Some(false),
                preupload_message_attachments: preupload,
                ..Default::default()
            };
            let store = PrivacyPreferencesStore::default();
            let (to, apply) = (PrivacyPreferencesStore::to_message, PrivacyPreferencesStore::apply_message);
            assert!(host::synced::verify_roundtrip_stability(&store, to, apply, &message));
        }
        assert_eq!(base::wire::When::parse("2026-06-04T16:10:00.000Z").unwrap().ms(), PREUPLOAD_MESSAGE_ATTACHMENTS_DEFAULT_ON_AFTER_MS);
        assert!(!get_preupload_message_attachments_default_for_user_id(Some(Id(5))));
    }
}
