// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the small profile, the profile window and the preview in the settings are put together from.

pub mod badge_list_modal;
pub mod loading_skeleton;
pub mod profile_preview;
pub mod profile_card;
pub mod profile_card_banner;
pub mod role_management;
pub mod surface_geometry;
pub mod surface_state;
pub mod user_profile_badges;
pub mod user_profile_shared;
pub mod voice_activity_card;
pub mod voice_activity_section;

use profile_preview::ProfilePreview;
use state::slots;
use user_profile_badges::UserProfileBadges;
use view::prelude::*;
use voice_activity_card::VoiceActivityCard;

pub fn register() {
    slots::VOICE_ACTIVITY_CARD.fill(|activity| jsx! { <VoiceActivityCard activity={activity} /> });
    slots::PROFILE_BADGES.fill(|shown| jsx! {
        <UserProfileBadges badges={shown.badges} isModal={shown.is_modal} maxVisible={shown.max_visible} />
    });
    slots::PROFILE_PREVIEW.fill(|edited| {
        let user = edited.user.clone();
        jsx! { <ProfilePreview user={user} edited={edited} /> }
    });
}
