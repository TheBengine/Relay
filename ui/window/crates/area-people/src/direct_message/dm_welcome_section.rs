// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/DMWelcomeSection.tsx

use super::friend_list_item::open_profile;
use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::user_constants::relationship_types;
use base::{tr, Id};
use css::DMWelcomeSection as styles;
use host::log::Logger;
use shared::avatar::StatusAwareAvatar;
use shared::controls::PictureStack;
use shared::guild_icon::GuildIcon;
use state::slots::{self, ChangeRelationship, MenuFor, ProfileBadges, RelationshipChange};
use state::user::account_gates::can_perform;
use state::user::nickname_utils::{format_tag_for_streamer_mode, get_nickname};
use state::user::user_profile::user_profile;
use state::user::user_profile_commands;
use state::{guilds, relationships, runtime_config, users, Channel, User};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::commands::context_menu_commands;
use ui::Trans;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::{Tooltip, TooltipMaxWidth};
use view::prelude::*;

const LOGGER: Logger = Logger::new("DMWelcomeSection");

fn change(user: Id, change: RelationshipChange) -> impl Fn(MouseEvent) + 'static {
    move |event| slots::CHANGE_RELATIONSHIP.call(ChangeRelationship { user, change, bypass_confirm: event.shift_key() })
}

/// What one can do about being friends; nothing for somebody blocked.
fn action_button(user: &User) -> Node {
    let id = user.id;
    if user.bot || runtime_config().friends_disabled() {
        return Node::Empty;
    }
    let known = relationships().get_relationship(id).map(|relationship| relationship.kind);
    match known {
        None => {
            let gate = can_perform(users().get_current_user().as_deref(), tier_gated_actions::FRIEND_REQUEST, false);
            let button = jsx! {
                <Button small={true} onClick={change(id, RelationshipChange::SendRequest)} disabled={!gate.allowed}
                    data-flx="channel.direct-message.dm-welcome-section.render-action-button.button.send-friend-request">
                    <Trans>{tr!("Send friend request")}</Trans>
                </Button>
            };
            if gate.allowed {
                return button;
            }
            jsx! {
                <Tooltip text={tr!("Add an email to add friends.")} maxWidth={TooltipMaxWidth::Xl}>
                    <div data-flx="channel.direct-message.dm-welcome-section.render-action-button.div">{button}</div>
                </Tooltip>
            }
        }
        Some(relationship_types::INCOMING_REQUEST) => jsx! {
            <div className={styles::actionButtonsContainer} data-flx="channel.direct-message.dm-welcome-section.render-action-button.action-buttons-container">
                <Button small={true} onClick={change(id, RelationshipChange::AcceptRequest)}
                    data-flx="channel.direct-message.dm-welcome-section.render-action-button.button.accept-friend-request">
                    {tr!("Accept friend request")}
                </Button>
                <Button variant={ButtonVariant::Secondary} small={true} onClick={change(id, RelationshipChange::IgnoreRequest)}
                    data-flx="channel.direct-message.dm-welcome-section.render-action-button.button.ignore-friend-request">
                    {tr!("Ignore friend request")}
                </Button>
            </div>
        },
        Some(relationship_types::OUTGOING_REQUEST) => jsx! {
            <Button variant={ButtonVariant::Secondary} small={true} onClick={change(id, RelationshipChange::CancelRequest)}
                data-flx="channel.direct-message.dm-welcome-section.render-action-button.button.cancel-friend-request">
                {tr!("Cancel friend request")}
            </Button>
        },
        Some(relationship_types::FRIEND) => jsx! {
            <Button variant={ButtonVariant::Secondary} small={true} onClick={change(id, RelationshipChange::RemoveFriend)}
                data-flx="channel.direct-message.dm-welcome-section.render-action-button.button.remove-friend">
                {tr!("Remove friend")}
            </Button>
        },
        Some(_) => Node::Empty,
    }
}

#[component]
pub fn DMWelcomeSection(user_id: Id, channel: Rc<Channel>) -> Node {
    let user = users().get_user(user_id);
    let profile = user_profile().get_profile(user_id, None);
    use_effect(user_id, move || {
        let retained = user_profile().retain_profile(user_id, None);
        move || drop(retained)
    });
    use_effect(user.clone(), with!((user) move || {
        let Some(user) = user else { return };
        view::spawn(async move {
            if let Err(error) = user_profile_commands::fetch(user.id, None).await {
                LOGGER.error(format!("Failed to fetch user profile: {error:?}"));
            }
        });
    }));
    let Some(user) = user else { return Node::Empty };

    let open_menu = Callback::new(with!((channel, user) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let (channel, user) = (channel.clone(), user.clone());
        let menu = move |on_close: Callback| {
            slots::DM_CONTEXT_MENU.call(MenuFor { about: (channel.clone(), Some(user.clone())), on_close })
        };
        context_menu_commands::open_from_event(&event, menu, Default::default());
    }));
    let display_name = get_nickname(&user, None, Some(channel.id));
    // `FLUXERBOT_ID`
    let tag = if user.id == Id(0) { format!("{display_name}#{}", user.discriminator).into() } else { user.tag() };
    let mutual = profile.as_ref().and_then(|profile| profile.mutual_guilds.clone()).unwrap_or_default();
    let pictures: Vec<Node> = mutual.iter().filter_map(|mutual| guilds().get_guild(mutual.id)).map(|guild| jsx! {
        <div className={styles::guildIconWrapper} data-flx="channel.direct-message.dm-welcome-section.render-mutual-guilds.guild-icon-wrapper">
            <GuildIcon id={guild.id} name={guild.name.clone()} icon={guild.icon.clone()} className={styles::guildIcon} sizePx={32.0} />
        </div>
    }).collect();
    let mutual_guilds = (!mutual.is_empty()).then(|| jsx! {
        <div className={styles::mutualGuildsContainer} data-flx="channel.direct-message.dm-welcome-section.render-mutual-guilds.mutual-guilds-container">
            {(!pictures.is_empty()).then(|| jsx! { <PictureStack pictures={pictures} size={32.0} maxVisible={3} /> })}
            <span className={styles::mutualGuildsText} data-flx="channel.direct-message.dm-welcome-section.render-mutual-guilds.mutual-guilds-text">
                {tr!("{count, plural, one {# mutual community} other {# mutual communities}}", count = mutual.len())}
            </span>
        </div>
    });
    let action = action_button(&user);
    let has_actions = mutual_guilds.is_some() || !matches!(action, Node::Empty);
    let badges = profile.map(|profile| profile.profile_badges.clone()).unwrap_or_default();
    jsx! {
        <div className={styles::welcomeSection} data-flx="channel.direct-message.dm-welcome-section.welcome-section">
            <div className={styles::profileSection} data-flx="channel.direct-message.dm-welcome-section.profile-section">
                <FocusRing offset={-2.0}>
                    <button type="button" onClick={move || open_profile(user_id)} onContextMenu={open_menu.clone()} aria-label={display_name.clone()}
                        className={styles::avatarButton} data-flx="channel.direct-message.dm-welcome-section.avatar-button.open-full-profile">
                        <StatusAwareAvatar user={user.clone()} size={80} showOffline={true} />
                    </button>
                </FocusRing>
                <FocusRing offset={-2.0}>
                    <button type="button" onClick={move || open_profile(user_id)} onContextMenu={open_menu} className={styles::usernameButton}
                        data-flx="channel.direct-message.dm-welcome-section.username-button.open-full-profile">
                        <span className={styles::username} data-flx="channel.direct-message.dm-welcome-section.username">
                            {format_tag_for_streamer_mode(&tag)}
                        </span>
                    </button>
                </FocusRing>
                {slots::PROFILE_BADGES.call(ProfileBadges { badges, max_visible: 7, is_modal: true })}
            </div>
            <p className={styles::welcomeText} data-flx="channel.direct-message.dm-welcome-section.welcome-text">
                <Trans>{tr!("Say hi to ")}</Trans>
                <strong data-flx="channel.direct-message.dm-welcome-section.strong"><Trans>{display_name}</Trans></strong>
                <Trans>{tr!(". Your DM starts here.")}</Trans>
            </p>
            {has_actions.then(|| jsx! {
                <div className={styles::actionSection} data-flx="channel.direct-message.dm-welcome-section.action-section">
                    {mutual_guilds}
                    {action}
                </div>
            })}
        </div>
    }
}
