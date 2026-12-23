// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/OwnProfileBadges.ts

use base::wire::ProfileBadgePreviewResponse;
use base::{Id, Str};
use rx::Obs;
use std::rc::Rc;

#[derive(Default)]
pub struct OwnProfileBadgesStore {
    value: Obs<Option<Rc<ProfileBadgePreviewResponse>>>,
    settings_key: Obs<Option<Str>>,
    loaded_for_user_id: Obs<Option<Id>>,
    loading: Obs<bool>,
}

impl OwnProfileBadgesStore {
    pub fn value(&self) -> Option<Rc<ProfileBadgePreviewResponse>> {
        self.value.get()
    }

    pub fn settings_key(&self) -> Option<Str> {
        self.settings_key.get()
    }

    pub fn loaded_for_user_id(&self) -> Option<Id> {
        self.loaded_for_user_id.get()
    }

    pub fn loading(&self) -> bool {
        self.loading.get()
    }

    pub fn begin_load(&self, user_id: Id) {
        rx::batch(|| {
            if self.loaded_for_user_id.get_untracked() != Some(user_id) {
                self.value.set(None);
                self.settings_key.set(None);
            }
            self.loading.set(true);
            self.loaded_for_user_id.set(Some(user_id));
        });
    }

    pub fn set_value(&self, user_id: Id, settings_key: Str, value: ProfileBadgePreviewResponse) {
        rx::batch(|| {
            self.value.set(Some(Rc::new(value)));
            self.settings_key.set(Some(settings_key));
            self.loaded_for_user_id.set(Some(user_id));
            self.loading.set(false);
        });
    }

    pub fn finish_load(&self) {
        self.loading.set(false);
    }

    pub fn value_for(&self, user_id: Option<Id>) -> Option<Rc<ProfileBadgePreviewResponse>> {
        if user_id.is_some() && self.loaded_for_user_id.get() == user_id { self.value.get() } else { None }
    }

    pub fn clear(&self) {
        rx::batch(|| {
            self.value.set(None);
            self.settings_key.set(None);
            self.loaded_for_user_id.set(None);
            self.loading.set(false);
        });
    }
}

rx::store!(pub fn own_profile_badges() -> OwnProfileBadgesStore = OwnProfileBadgesStore::default(););
