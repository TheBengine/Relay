// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/invite/components/modals/InviteAcceptModal.tsx, invite/utils/{GuildInviteActionState,
// GroupDmInviteCounts}.ts and auth/flow/{InviteHeader,AuthErrorState,AuthLoadingState}.tsx
//
// Left out: offering an account on another server, looking at a community before joining, and communities for adults only.

use crate::said;
use base::constants::guild_constants::guild_features;
use base::constants::channel_constants::invite_types;
use base::time::local_number;
use base::wire::Invite;
use base::{texts, tr, Id};
use css::{AuthPageStyles as auth_styles, InviteAcceptModal as styles};
use icons::QuestionIcon;
use shared::controls::GuildBadge;
use shared::guild_icon::GuildIcon;
use state::app::active_instance_product_name::get_active_instance_product_name;
use state::invite::invite_commands;
use state::invite::invites::InviteSlot;
use state::user::locale_utils::get_formatting_locale;
use state::user::{avatar_utils, nickname_utils};
use state::{channels, guild_members, invites, users, User};
use std::collections::HashSet;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::base_avatar::BaseAvatar;
use ui::components::spinner::Spinner;
use ui::dialogs::{modal, ModalSize};
use ui::Button;
use view::prelude::*;

const ICON_SIZE: f64 = 80.0;

fn count_text(count: u32) -> String {
    local_number(count.into(), &get_formatting_locale(), "{}")
}

fn count_item(dot: &'static str, dot_flx: String, item_flx: String, text_flx: String, text: Str) -> Node {
    jsx! {
        <div className={auth_styles::entityStat} data-flx={item_flx}>
            <div className={dot} data-flx={dot_flx} />
            <span className={auth_styles::statText} data-flx={text_flx}>{said(text)}</span>
        </div>
    }
}

fn members_text(count: u32) -> Str {
    tr!("{formattedMemberCount} {memberCount, plural, one {member} other {members}}", formattedMemberCount = count_text(count), memberCount = count)
}

fn guild_header(invite: &Invite) -> Node {
    let Some(guild) = invite.guild.value() else { return Node::Empty };
    let flx = |part: &str| format!("auth.flow.invite-header.guild-invite-header.{part}");
    let features: Rc<[Str]> = guild.features.cloned().unwrap_or_default().into();
    let online = tr!("{formattedPresenceCount} online", formattedPresenceCount = count_text(invite.presence_count.or(0)));
    jsx! {
        <div className={auth_styles::entityHeader} data-flx={flx("entity-header")}>
            <div className={auth_styles::entityIconWrapper} data-flx={flx("entity-icon-wrapper")}>
                <GuildIcon id={guild.id} name={guild.name.cloned().unwrap_or_default()} icon={guild.icon.cloned()} className={auth_styles::entityIcon}
                    sizePx={ICON_SIZE} data-flx={flx("entity-icon")} />
            </div>
            <div className={auth_styles::entityDetails} data-flx={flx("entity-details")}>
                <p className={auth_styles::entityText} data-flx={flx("entity-text")}>{said(tr!("You've been invited to join"))}</p>
                <div className={auth_styles::entityTitleWrapper} data-flx={flx("entity-title-wrapper")}>
                    <h2 className={auth_styles::entityTitle} data-flx={flx("entity-title")}>{guild.name.cloned()}</h2>
                    <GuildBadge features={features} />
                </div>
                <div className={auth_styles::entityStats} data-flx={flx("entity-stats")}>
                    {count_item(auth_styles::onlineDot, flx("online-dot"), flx("entity-stat"), flx("stat-text"), online)}
                    {count_item(auth_styles::offlineDot, flx("offline-dot"), flx("entity-stat--2"), flx("stat-text--2"), members_text(invite.member_count.or(0)))}
                </div>
            </div>
        </div>
    }
}

/// Who is in the group as far as this window knows it, or what the invitation says.
fn group_member_count(invite: &Invite) -> u32 {
    match invite.channel.value().and_then(|channel| channels().get_channel(channel.id)) {
        Some(channel) => channel.recipient_ids.iter().copied().chain(users().current_user_id()).collect::<HashSet<Id>>().len() as u32,
        None => invite.member_count.or(0),
    }
}

fn group_header(invite: &Invite) -> Node {
    let flx = |part: &str| format!("auth.flow.invite-header.group-dm-invite-header.{part}");
    let inviter = invite.inviter.value();
    jsx! {
        <div className={auth_styles::entityHeader} data-flx={flx("entity-header")}>
            {inviter.map(|user| jsx! {
                <BaseAvatar size={ICON_SIZE} avatarUrl={avatar_utils::get_user_avatar_url(user.id, user.avatar.value().map(|avatar| &**avatar), false, None)}
                    data-flx={flx("base-avatar")} />
            })}
            <div className={auth_styles::entityDetails} data-flx={flx("entity-details")}>
                <p className={auth_styles::entityText} data-flx={flx("entity-text")}>{said(tr!("You've been invited to join a group DM by"))}</p>
                {inviter.map(|user| jsx! {
                    <h2 className={auth_styles::entityTitle} data-flx={flx("entity-title")}>{nickname_utils::get_display_name(&User::new(user))}</h2>
                })}
                <div className={auth_styles::entityStats} data-flx={flx("entity-stats")}>
                    {count_item(auth_styles::offlineDot, flx("offline-dot"), flx("entity-stat"), flx("stat-text"), members_text(group_member_count(invite)))}
                </div>
            </div>
        </div>
    }
}

/// `inviteState`: nothing yet, nothing at all, or the invitation.
#[component]
fn InviteBody(code: Str, invite_state: Option<InviteSlot>, is_accepting: State<bool>) -> Node {
    let Some(slot) = invite_state.filter(|slot| !slot.loading) else {
        return jsx! {
            <div className={styles::stateHost} data-flx="invite.invite-accept-modal.render-body.state-host">
                <div className={auth_styles::loadingContainer} data-flx="auth.flow.auth-loading-state.loading-container">
                    <Spinner data-flx="auth.flow.auth-loading-state.spinner" />
                </div>
            </div>
        };
    };
    let Some(invite) = slot.data.filter(|_| slot.error.is_none()) else {
        return jsx! {
            <div className={styles::stateHost} data-flx="invite.invite-accept-modal.render-body.state-host--2">
                <div className={auth_styles::errorContainer} data-flx="auth.flow.auth-error-state.error-container">
                    <div className={auth_styles::errorIcon} data-flx="auth.flow.auth-error-state.error-icon">
                        <QuestionIcon className={auth_styles::errorIconSvg} data-flx="auth.flow.auth-error-state.error-icon-svg" />
                    </div>
                    <h1 className={auth_styles::errorTitle} data-flx="auth.flow.auth-error-state.error-title">{tr!("Invite not found")}</h1>
                    <p className={auth_styles::errorText} data-flx="auth.flow.auth-error-state.error-text">
                        {tr!("This invite may have expired or been deleted.")}
                    </p>
                </div>
            </div>
        };
    };
    let guild = invite.guild.value().filter(|_| invite.r#type == invite_types::GUILD);
    let is_member = guild.is_some_and(|guild| users().current_user_id().is_some_and(|me| guild_members().get_member(guild.id, me).is_some()));
    let has = |feature: &str| guild.and_then(|guild| guild.features.value()).is_some_and(|features| features.iter().any(|one| **one == *feature));
    let is_paused = has(guild_features::INVITES_DISABLED) && !is_member;
    let is_group = invite.r#type == invite_types::GROUP_DM;
    let label = match () {
        () if is_group => tr!("Join group DM"),
        () if is_paused => tr!("Invites paused"),
        () if is_member => tr!("Go to community"),
        () => texts::JOIN_COMMUNITY.into(),
    };
    let accept = move || {
        let code = code.clone();
        is_accepting.set(true);
        view::spawn(async move {
            match invite_commands::accept_and_transition_to_channel(&code).await {
                Ok(()) => modal_commands::pop(),
                Err(_) => is_accepting.set(false),
            }
        });
    };
    let why_paused = if has(guild_features::RAID_DETECTED) {
        tr!("{productName} detected a potential raid in this community. Invites are paused, so new users cannot join right now.", productName = get_active_instance_product_name())
    } else {
        tr!("This community has paused invites. You can try again later.")
    };
    jsx! {
        <div className={styles::cardInner} data-flx="invite.invite-accept-modal.render-body.card-inner--2">
            {if is_group { group_header(&invite) } else { guild_header(&invite) }}
            {is_paused.then(|| jsx! {
                <p className={styles::disabledText} data-flx="invite.invite-accept-modal.render-body.disabled-text">{why_paused}</p>
            })}
            <div className={styles::actions} data-flx="invite.invite-accept-modal.render-body.actions--2">
                <Button onClick={accept} disabled={is_accepting.get() || is_paused} submitting={is_accepting.get()}
                    data-flx="invite.invite-accept-modal.render-body.button.accept--2">{label}</Button>
            </div>
        </div>
    }
}

#[component]
pub fn InviteAcceptModal(code: Str) -> Node {
    let invite_state = invites().get_invite(&code);
    let is_accepting = use_state(|| false);
    use_effect((code.clone(), invite_state.is_none()), with!((code, invite_state) move || {
        if invite_state.is_none() {
            view::spawn(async move {
                let _ = invite_commands::fetch_with_coalescing(&code).await;
            });
        }
    }));
    let guild = invite_state.as_ref().and_then(|slot| slot.data.as_ref()?.guild.cloned());
    let splash = guild.and_then(|guild| Some(avatar_utils::get_guild_splash_url(guild.id, Some(guild.splash.value()?)))).filter(|url| !url.is_empty());
    let (picture, picture_flx, url) = match splash {
        Some(url) => (styles::splashImage, "invite.invite-accept-modal.splash-image", url),
        None => (styles::patternImage, "invite.invite-accept-modal.pattern-image", css::files::IMAGES_I_LIKE_FOOD_SVG.into()),
    };
    jsx! {
        <modal::Root size={ModalSize::Large} className={styles::root} centered onClose={modal_commands::pop} data-flx="invite.invite-accept-modal.root">
            <modal::ScreenReaderLabel text={tr!("Accept invite")} />
            <modal::InsetCloseButton onClick={modal_commands::pop} disabled={is_accepting.get()} />
            <div className={styles::background} aria-hidden data-flx="invite.invite-accept-modal.background">
                <div className={picture} style={style! { "background-image" => format!("url({url})") }} data-flx={picture_flx} />
            </div>
            <div className={styles::cardHost} data-flx="invite.invite-accept-modal.card-host">
                <div className={styles::card} data-flx="invite.invite-accept-modal.card">
                    <InviteBody code={code} inviteState={invite_state} isAccepting={is_accepting} />
                </div>
            </div>
        </modal::Root>
    }
}

/// One window for each invitation.
pub fn open(code: Str) {
    let key = format!("invite-accept-{code}");
    modal_commands::push_with_key(modal_commands::modal(move || jsx! { <InviteAcceptModal code={code.clone()} /> }), key);
}
