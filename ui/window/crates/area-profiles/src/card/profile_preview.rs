// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/profile/ProfilePreview.tsx, for the own profile everywhere: Relay has no
// profile for one community, and does not know when somebody joined.

use super::profile_card::{ProfileCardContent, ProfileCardFooter, ProfileCardLayout, ProfileCardUserInfo};
use super::profile_card_banner::ProfileCardBanner;
use super::surface_state::{profile_card_display, use_autoplay_expanded_profile_animations};
use super::user_profile_badges::UserProfileBadges;
use super::user_profile_shared::{UserProfileBio, UserProfileTimezoneInfo};
use crate::profile_window::{open_preview, Preview};
use crate::status::custom_status_display::CustomStatusDisplay;
use base::tr;
use base::wire::{self, Field};
use css::ProfilePreview as styles;
use icons::ChatTeardropIcon;
use state::own_profile_badges;
use state::slots;
use state::user::custom_status::CustomStatus;
use state::user::profile::Profile;
use state::user::profile_display_utils::{ProfileDisplayContext, ProfilePreviewOverrides};
use state::user::profile_utils::{create_mock_profile, MockProfile};
use state::User;
use std::rc::Rc;
use ui::button::Button;
use ui::{Tooltip, TooltipMaxWidth, Trans};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

/// What is written and not saved yet; without it the person as they are.
fn person_and_profile(user: &Rc<User>, edited: Option<&slots::ProfilePreview>) -> (Rc<User>, Rc<Profile>) {
    let cached = || own_profile_badges().value_for(Some(user.id)).map(|value| value.profile_badges.to_vec()).unwrap_or_default();
    let Some(edited) = edited else {
        return (user.clone(), Rc::new(create_mock_profile(user, MockProfile { profile_badges: cached(), ..Default::default() })));
    };
    let person = Rc::new(user.with_updates(
        &wire::User {
            bio: Field::Is(edited.bio.clone()),
            pronouns: edited.pronouns.clone().into(),
            global_name: edited.global_name.clone().into(),
            ..Default::default()
        },
        false,
    ));
    let profile = create_mock_profile(&person, MockProfile {
        preview_banner_url: edited.banner_url.clone(),
        has_cleared_banner: edited.has_cleared_banner,
        preview_bio: Field::Is(edited.bio.clone()),
        preview_pronouns: edited.pronouns.clone().into(),
        preview_accent_color: edited.accent_color.into(),
        profile_badges: edited.badges.clone().unwrap_or_else(cached),
        ..Default::default()
    });
    (person, Rc::new(profile))
}

/// `preview_custom_status` instead of the person's own.
#[component]
pub fn ProfilePreview(
    user: Rc<User>,
    edited: Option<slots::ProfilePreview>,
    #[default(true)] show_message_button: bool,
    #[default(true)] show_preview_label: bool,
    preview_custom_status: Option<Option<CustomStatus>>,
) -> Node {
    let (person, profile) = person_and_profile(&user, edited.as_ref());
    let overrides = edited.as_ref().map_or_else(ProfilePreviewOverrides::default, |edited| ProfilePreviewOverrides {
        preview_avatar_url: edited.avatar_url.clone(),
        preview_banner_url: edited.banner_url.clone(),
        preview_accent_color: edited.accent_color,
        has_cleared_avatar: edited.has_cleared_avatar,
        has_cleared_banner: edited.has_cleared_banner,
        ..Default::default()
    });
    let context = ProfileDisplayContext {
        user: user.clone(),
        profile: Some(profile.clone()),
        guild_id: None,
        guild_member: None,
        guild_member_profile: None,
    };
    let always_animate = use_autoplay_expanded_profile_animations();
    let display = profile_card_display(&context, &overrides, Some(&person), None);
    let pronouns = person.pronouns.value().cloned();
    let status_of = preview_custom_status.is_none().then_some(user.id);
    let open = Callback::new(with!((person, profile) move |()| {
        open_preview(Preview { user: person.clone(), profile: profile.clone(), overrides: overrides.clone() });
    }));
    let key_down = with!((open) move |event: KeyboardEvent| {
        if matches!(event.key().as_str(), "Enter" | " ") {
            event.prevent_default();
            open.run();
        }
    });
    let message_icon = jsx! { <ChatTeardropIcon className={styles::messageIcon} data-flx="user.profile.profile-preview.message-icon" /> };
    jsx! {
        <FocusRing offset={-2}>
            <div className={styles::previewInteractive} role="group"
                aria-label={tr!("Profile preview (press Enter to open full preview)")} onKeyDown={key_down}
                data-flx="user.profile.profile-preview.preview-interactive.preview-key-down">
                <ProfileCardLayout borderColor={&display.accent_color} showPreviewLabel={show_preview_label}>
                    <ProfileCardBanner banner={display.banner} bannerColor={display.accent_color} user={user} avatar={display.avatar}
                        onAvatarClick={open.clone()} />
                    <UserProfileBadges badges={profile.profile_badges.clone()} data-flx="user.profile.profile-preview.user-profile-badges" />
                    <ProfileCardContent>
                        <ProfileCardUserInfo displayName={person.display_name()} user={&person} pronouns={pronouns} onClick={open.clone()} />
                        <div className={styles::profileCustomStatus} data-flx="user.profile.profile-preview.profile-custom-status">
                            <CustomStatusDisplay userId={status_of} customStatus={preview_custom_status}
                                className={styles::profileCustomStatusText} allowJumboEmoji maxLines={0} alwaysAnimate={always_animate} />
                        </div>
                        <UserProfileBio profile={&profile} onShowMore={open} />
                        <UserProfileTimezoneInfo profile={profile} />
                    </ProfileCardContent>
                    {show_message_button.then(|| jsx! {
                        <ProfileCardFooter>
                            <Tooltip text={tr!("You can't message yourself")} maxWidth={TooltipMaxWidth::Xl}>
                                <div className={styles::messageButtonWrapper} aria-label={tr!("You can't message yourself")}
                                    data-flx="user.profile.profile-preview.message-button-wrapper">
                                    <Button small fitContainer leftIcon={message_icon} disabled data-flx="user.profile.profile-preview.button">
                                        <Trans>"Message"</Trans>
                                    </Button>
                                </div>
                            </Tooltip>
                        </ProfileCardFooter>
                    })}
                </ProfileCardLayout>
            </div>
        </FocusRing>
    }
}
