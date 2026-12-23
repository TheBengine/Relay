// SPDX-License-Identifier: AGPL-3.0-or-later

//! The large profile.

use state::user::profile::Profile;
use state::user::profile_display_utils::ProfilePreviewOverrides;
use state::User;
use std::rc::Rc;

pub fn open_preview(_user: Rc<User>, _profile: Rc<Profile>, _overrides: ProfilePreviewOverrides) {}
