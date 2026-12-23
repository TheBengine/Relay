// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/popouts/UserProfilePopout.tsx

use crate::card::loading_skeleton::UserProfileLoadingSkeleton;
use crate::card::profile_card::*;
use crate::card::profile_card_banner::ProfileCardBanner;
use crate::card::surface_geometry::popout_geometry_style;
use crate::card::surface_state::*;
use crate::card::user_profile_badges::UserProfileBadges;
use crate::card::user_profile_shared::*;
use crate::card::voice_activity_section::VoiceActivitySection;
use crate::dm_action_utils::{ask_to_open_blocked_dm, open_dm_channel_or_show_error};
use crate::menus::{get_user_menu_avatar_url, get_user_menu_banner_url, UserImageMenuItems};
use crate::status::custom_status_display::CustomStatusDisplay;
use base::{tr, Id, Permissions};
use css::UserProfilePopout as styles;
use host::log::Logger;
use icons::{ChatTeardropIcon, PencilIcon};
use shared::use_hover::use_hover;
use state::permissions::permission::On;
use state::user::nickname_utils::{format_nickname_for_streamer_mode, get_nickname};
use state::user::profile_display_utils::ProfileDisplayContext;
use state::user::profile_edit_access::{can_edit_own_profile_badges, can_open_profile_editor};
use state::user::profile_guild_membership::resolve_profile_guild_membership;
use state::user::profile_utils::create_mock_profile;
use state::user::user_profile_commands::open_user_profile;
use state::{
    guild_members, member_presence_subscription, permission, presence, relationships, runtime_config, slots, users, GuildMember, User,
};
use std::rc::Rc;
use ui::button::Button;
use ui::commands::context_menu_commands;
use ui::Trans;
use ui_base::focus_ring::FocusRingScope;
use view::prelude::*;

const LOGGER: Logger = Logger::new("UserProfilePopout");

/// Asks for what the community knows of this person, for as long as the popout is open.
pub fn use_member_presence(user_id: Id, guild_id: Option<Id>, is_webhook: bool, is_given: bool) {
    use_effect((guild_id, user_id, is_webhook, is_given), move || {
        let guild_id = guild_id.filter(|_| !is_webhook)?;
        member_presence_subscription().touch_member(guild_id, user_id);
        if !is_given && untracked(|| guild_members().get_member(guild_id, user_id)).is_none() {
            view::spawn(async move {
                if let Err(error) = guild_members().fetch_members(guild_id, None, None, Some(vec![user_id]), None, false).await {
                    LOGGER.error(format!("Failed to fetch guild member {error:?}"));
                }
            });
        }
        Some(move || member_presence_subscription().unsubscribe(guild_id, user_id))
    });
}

/// The menu on a picture; `None` without a picture of the person's own.
fn picture_menu(avatar: Option<Str>, banner: Option<Str>) -> Option<Callback<MouseEvent>> {
    (avatar.is_some() || banner.is_some()).then(|| Callback::new(move |event: MouseEvent| {
        let menu = with!((avatar, banner) move |on_close: Callback| jsx! {
            <UserImageMenuItems avatarUrl={&avatar} bannerUrl={&banner} onClose={on_close} />
        });
        context_menu_commands::open_from_event(&event, menu, Default::default());
    }))
}

#[component]
pub fn UserProfilePopout(
    user: Rc<User>,
    is_webhook: bool,
    guild_id: Option<Id>,
    guild_member: Option<Rc<GuildMember>>,
    on_close: Callback,
) -> Node {
    let user_id = user.id;
    let is_person = !is_webhook;
    let (hover_ref, is_hovering) = use_hover();
    let container = use_ref(|| None::<HtmlElement>);
    let fallback = use_memo(user.clone(), || Rc::new(create_mock_profile(&user, Default::default())));
    let surface = use_user_profile_surface_state(user_id, guild_id.filter(|_| is_person), is_person, fallback);
    use_member_presence(user_id, guild_id, is_webhook, guild_member.is_some());
    let always_animate = use_autoplay_expanded_profile_animations();

    let profile = surface.profile.clone();
    let membership = resolve_profile_guild_membership(profile.as_deref(), guild_id, Some(user_id), true);
    let of_profile = membership.member();
    let is_in_guild = profile.as_ref().and_then(|profile| profile.guild_id).is_some_and(|of| Some(of) == guild_id);
    let member = if is_in_guild {
        of_profile.clone().or_else(|| guild_members().get_member(guild_id?, user_id)).or(guild_member)
    } else {
        of_profile.clone()
    };
    let roles = match &of_profile {
        Some(_) => membership.roles().to_vec(),
        None => member.as_ref().map(|member| member.display_roles()).unwrap_or_default(),
    };
    let can_manage_roles = guild_id.is_some_and(|guild| permission().can(Permissions::MANAGE_ROLES, On::Guild(guild)));
    let is_current_user = users().current_user_id() == Some(user_id);
    let is_blocked = relationships().is_blocked(user_id);
    let shows_footer = is_person && (is_current_user || !runtime_config().direct_messages_disabled());
    let nick = member.as_ref().and_then(|member| member.nick.clone()).filter(|nick| !nick.is_empty());
    let display_name = match nick {
        Some(nick) => format_nickname_for_streamer_mode(&nick),
        None => get_nickname(&user, guild_id, None),
    };
    let context = ProfileDisplayContext {
        user: user.clone(),
        guild_id: profile.as_ref().and_then(|profile| profile.guild_id),
        guild_member: member,
        guild_member_profile: profile.as_ref().and_then(|profile| profile.guild_member_profile.clone()),
        profile: profile.clone(),
    };
    let display = profile_card_display(&context, &Default::default(), None, None);
    let accent_color = display.accent_color.clone();
    if surface.shows_skeleton() {
        return jsx! {
            <FocusRingScope containerRef={container}>
                <div ref={container} data-flx="user.user-profile-popout.skeleton.container">
                    <UserProfileLoadingSkeleton borderColor={accent_color} />
                </div>
            </FocusRingScope>
        };
    }

    let open = |auto_focus_note: bool| {
        is_person.then(|| Callback::new(with!((on_close) move |()| {
            open_user_profile(user_id, guild_id, auto_focus_note);
            on_close.run();
        })))
    };
    let avatar_menu = picture_menu(get_user_menu_avatar_url(&context, &Default::default()).filter(|_| is_person), None);
    let banner_menu = picture_menu(None, get_user_menu_banner_url(&context, &Default::default()).filter(|_| is_person));
    let edit_badges = can_edit_own_profile_badges(user_id, profile.as_deref()).then(|| Callback::new(with!((on_close) move |()| {
        slots::OPEN_USER_SETTINGS_SECTION.call(("my_profile", "profile-badges".into()));
        on_close.run();
    })));
    let custom_status = presence().get_custom_status(user_id).filter(|_| is_person);
    let pronouns = display.profile_data.as_ref().and_then(|data| data.pronouns.clone());
    let action = if is_current_user && can_open_profile_editor(Some(&user)) {
        let icon = jsx! { <PencilIcon className={styles::iconSmall} data-flx="user.user-profile-popout.icon-small--2" /> };
        let edit = with!((on_close) move || {
            slots::OPEN_USER_SETTINGS.call(Some("my_profile"));
            on_close.run();
        });
        jsx! {
            <Button small fitContainer leftIcon={icon} onClick={edit} data-flx="user.user-profile-popout.button.edit-profile">
                <Trans>"Edit profile"</Trans>
            </Button>
        }
    } else if !is_current_user {
        let icon = jsx! { <ChatTeardropIcon className={styles::iconSmall} data-flx="user.user-profile-popout.icon-small--3" /> };
        let message = with!((on_close, display_name) move || {
            if is_blocked {
                let close = on_close.clone();
                ask_to_open_blocked_dm(user_id, display_name.clone(), move || close.run());
            } else {
                on_close.run();
                view::spawn(open_dm_channel_or_show_error(user_id));
            }
        });
        let label = if is_blocked { jsx! { <>{tr!("Open DM")}</> } } else { jsx! { <Trans>"Message"</Trans> } };
        jsx! {
            <Button small fitContainer leftIcon={icon} onClick={message} data-flx="user.user-profile-popout.button.open-blocked-dm">{label}</Button>
        }
    } else {
        Node::Empty
    };
    let note = open(true).map(|open_note| jsx! { <ProfileCardActions userId={user_id} isHovering={is_hovering} onNoteClick={open_note} /> });
    let badges = profile.as_ref().map(|profile| profile.profile_badges.clone()).unwrap_or_default();
    let is_limited = is_person && profile.as_ref().is_some_and(|profile| profile.profile_limited);
    jsx! {
        <FocusRingScope containerRef={container}>
            <div ref={container} data-flx="user.user-profile-popout.div">
                <ProfileCardLayout borderColor={&accent_color} hoverRef={hover_ref} className={styles::profilePopoutCard}
                    style={popout_geometry_style()}>
                    <ProfileCardBanner banner={display.banner} bannerColor={accent_color} user={&user} avatar={display.avatar}
                        disablePresence={is_webhook} isClickable={is_person} onAvatarClick={open(false)} onAvatarContextMenu={avatar_menu}
                        onBannerContextMenu={banner_menu} />
                    {is_person.then(|| jsx! {
                        <UserProfileBadges badges={badges} onEditBadges={edit_badges} data-flx="user.user-profile-popout.user-profile-badges" />
                    })}
                    <ProfileCardContent isWebhook={is_webhook}>
                        {(is_person && surface.load_error).then(|| jsx! {
                            <div className={styles::profileDataWarning} data-flx="user.user-profile-popout.profile-data-warning">
                                <UserProfileDataWarning />
                            </div>
                        })}
                        {is_limited.then(|| jsx! {
                            <div className={styles::profileDataWarning} data-flx="user.user-profile-popout.profile-limited-notice">
                                <LimitedProfileNotice />
                            </div>
                        })}
                        <ProfileCardUserInfo displayName={display_name} displayNameClassName={styles::profileDisplayName} user={&user}
                            pronouns={pronouns} showUsername={is_person} isClickable={is_person} isWebhook={is_webhook} onClick={open(false)}
                            actions={note} />
                        {custom_status.map(|status| jsx! {
                            <div className={styles::profileCustomStatus} data-flx="user.user-profile-popout.profile-custom-status">
                                <CustomStatusDisplay customStatus={Some(Some(status))} className={styles::profileCustomStatusText}
                                    allowJumboEmoji maxLines={0} alwaysAnimate={always_animate} />
                            </div>
                        })}
                        {is_person.then(|| jsx! { <VoiceActivitySection userId={user_id} onNavigate={on_close.clone()} /> })}
                        {profile.as_ref().map(|profile| jsx! {
                            <>
                                <UserProfileBio profile={profile} onShowMore={open(false).unwrap_or_else(|| Callback::new(|()| ()))} />
                                <UserProfileTimezoneInfo profile={profile} />
                                {is_person.then(|| jsx! {
                                    <UserProfileRoles profile={profile} userId={user_id} memberRoles={roles} canManageRoles={can_manage_roles} />
                                })}
                            </>
                        })}
                    </ProfileCardContent>
                    {shows_footer.then(|| jsx! { <ProfileCardFooter>{action}</ProfileCardFooter> })}
                </ProfileCardLayout>
            </div>
        </FocusRingScope>
    }
}
