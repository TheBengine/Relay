// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/{GuildAuditLogSentence,GuildAuditLogTabComponents}.tsx and
// guild/utils/guild_tabs/{GuildAuditLogTabUtils.ts,audit_log/*.ts}

//! One line of the activity log. Relay's log only says who did what to which (`changes`, `options` and `reason` are
//! always empty), so of the source's sentences only those are here that come out of that, and no line opens.

use crate::said;
use base::constants::audit_log_action_type::audit_log_action_type as actions;
use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::GuildAuditLogTab as styles;
use state::app::i18n_display_constants::EVERYONE_MENTION;
use state::guild::guild_commands::GuildAuditLogEntryResponse;
use state::user::user_profile_commands;
use state::{channels, guilds, users, User};
use std::rc::Rc;
use ui::commands::text_copy_commands;
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// `AuditLogTargetType`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    All,
    Guild,
    Channel,
    User,
    Role,
    Invite,
    Webhook,
    Emoji,
    Sticker,
    Message,
}

pub fn get_target_type(action: u32) -> Target {
    match action {
        actions::GUILD_UPDATE => Target::Guild,
        actions::CHANNEL_CREATE..=actions::CHANNEL_OVERWRITE_DELETE => Target::Channel,
        actions::STAGE_INSTANCE_CREATE | actions::STAGE_INSTANCE_UPDATE | actions::STAGE_INSTANCE_DELETE => Target::Channel,
        actions::THREAD_CREATE | actions::THREAD_UPDATE | actions::THREAD_DELETE => Target::Channel,
        actions::MEMBER_KICK..=actions::BOT_ADD => Target::User,
        actions::ROLE_CREATE | actions::ROLE_UPDATE | actions::ROLE_DELETE => Target::Role,
        actions::INVITE_CREATE | actions::INVITE_UPDATE | actions::INVITE_DELETE => Target::Invite,
        actions::WEBHOOK_CREATE | actions::WEBHOOK_UPDATE | actions::WEBHOOK_DELETE => Target::Webhook,
        actions::EMOJI_CREATE | actions::EMOJI_UPDATE | actions::EMOJI_DELETE => Target::Emoji,
        actions::STICKER_CREATE | actions::STICKER_UPDATE | actions::STICKER_DELETE => Target::Sticker,
        actions::MESSAGE_DELETE | actions::MESSAGE_BULK_DELETE | actions::MESSAGE_PIN | actions::MESSAGE_UNPIN => Target::Message,
        _ => Target::All,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Create,
    Update,
    Delete,
}

pub fn get_action_kind(action: u32) -> ActionKind {
    match action {
        actions::CHANNEL_CREATE
        | actions::CHANNEL_OVERWRITE_CREATE
        | actions::ROLE_CREATE
        | actions::INVITE_CREATE
        | actions::WEBHOOK_CREATE
        | actions::EMOJI_CREATE
        | actions::STICKER_CREATE
        | actions::BOT_ADD
        | actions::MESSAGE_PIN
        | actions::THREAD_CREATE
        | actions::STAGE_INSTANCE_CREATE => ActionKind::Create,
        actions::GUILD_UPDATE
        | actions::CHANNEL_UPDATE
        | actions::CHANNEL_OVERWRITE_UPDATE
        | actions::MEMBER_UPDATE
        | actions::MEMBER_ROLE_UPDATE
        | actions::ROLE_UPDATE
        | actions::INVITE_UPDATE
        | actions::WEBHOOK_UPDATE
        | actions::EMOJI_UPDATE
        | actions::STICKER_UPDATE
        | actions::MEMBER_MOVE
        | actions::MEMBER_DISCONNECT
        | actions::THREAD_UPDATE
        | actions::STAGE_INSTANCE_UPDATE => ActionKind::Update,
        _ => ActionKind::Delete,
    }
}

/// What follows the name of who did it.
#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(&'static str),
    User(Id),
    /// `None`: not said which.
    Channel(Option<Id>),
    Role(Option<Id>),
    /// The code of an invite, which Relay keeps to itself.
    Code,
}

fn sentence(entry: &GuildAuditLogEntryResponse) -> Vec<Part> {
    use Part::*;
    let target = entry.target_id.as_deref().and_then(Id::parse);
    let is_own = target.is_some() && target == entry.user_id;
    let text = |text| vec![Text(text)];
    let member = |own, other, target: Option<Id>| match is_own {
        true => vec![Text(own)],
        false => vec![Text(other), User(target.unwrap_or_default())],
    };
    match entry.action_type {
        actions::GUILD_UPDATE => text(" updated the community settings"),
        actions::CHANNEL_CREATE => vec![Text(" created the channel "), Channel(target)],
        actions::CHANNEL_UPDATE => vec![Text(" updated the channel "), Channel(target)],
        actions::CHANNEL_DELETE => vec![Text(" deleted the channel "), Channel(target)],
        // The target is the channel, but the source looks for a role there.
        actions::CHANNEL_OVERWRITE_UPDATE => {
            vec![Text(" updated the permission override for the role "), Role(target), Text(" in "), Channel(None)]
        }
        actions::MEMBER_UPDATE => member(" updated their community profile", " updated ", target),
        actions::MEMBER_ROLE_UPDATE => member(" updated their roles", " updated the roles of ", target),
        actions::ROLE_CREATE => vec![Text(" created the role "), Role(target)],
        actions::ROLE_UPDATE => vec![Text(" updated the role "), Role(target)],
        actions::ROLE_DELETE => vec![Text(" deleted the role "), Role(target)],
        actions::INVITE_CREATE => vec![Text(" created the invite "), Code],
        actions::INVITE_DELETE => vec![Text(" deleted the invite "), Code],
        actions::WEBHOOK_CREATE => text(" created a webhook"),
        actions::WEBHOOK_UPDATE => text(" updated a webhook"),
        actions::WEBHOOK_DELETE => text(" deleted a webhook"),
        actions::EMOJI_CREATE => text(" added an emoji"),
        actions::EMOJI_UPDATE => text(" updated an emoji"),
        actions::EMOJI_DELETE => text(" deleted an emoji"),
        actions::MESSAGE_DELETE => text(" deleted a message"),
        actions::MESSAGE_PIN => text(" pinned a message"),
        actions::MESSAGE_UNPIN => text(" unpinned a message"),
        actions::STAGE_INSTANCE_UPDATE => vec![Text(" updated the stage in "), Channel(None)],
        _ => text(" made a change that this version of the app cannot show"),
    }
}

/// Runs `action` on a click and on Enter or Space, and keeps both from what is around it.
fn on_press(action: impl Fn() + Clone + 'static) -> (impl Fn(MouseEvent), impl Fn(KeyboardEvent)) {
    let click = with!((action) move |event: MouseEvent| {
        event.stop_propagation();
        action();
    });
    let key = move |event: KeyboardEvent| {
        event.stop_propagation();
        if is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            action();
        }
    };
    (click, key)
}

#[component]
fn ClickableUser(user: Rc<User>, guild_id: Id) -> Node {
    let id = user.id;
    let (click, key) = on_press(move || {
        user_profile_commands::open_user_profile(id, Some(guild_id), false);
    });
    jsx! {
        <FocusRing offset={-2.0} data-flx="guild.guild-tabs.guild-audit-log-tab-components.clickable-user.focus-ring">
            <span className={styles::clickableUser} onClick={click} onKeyDown={key} role="button" tabIndex={0}
                data-flx="guild.guild-tabs.guild-audit-log-tab-components.clickable-user.clickable-user">
                <span className={styles::clickableUserName}
                    data-flx="guild.guild-tabs.guild-audit-log-tab-components.clickable-user.clickable-user-name">
                    {user.display_name()}
                </span>
            </span>
        </FocusRing>
    }
}

#[component]
fn CopyIdInline(id: Str, children: Node) -> Node {
    let (click, key) = on_press(move || {
        let id = id.clone();
        view::spawn(async move {
            text_copy_commands::copy(&id, false).await;
        });
    });
    jsx! {
        <Tooltip text={tr!("Click to copy ID")}>
            <FocusRing offset={-2.0} data-flx="guild.guild-tabs.guild-audit-log-tab-components.copy-id-inline.focus-ring">
                <span className={styles::copyIdInline} onClick={click} onKeyDown={key} role="button" tabIndex={0}
                    data-flx="guild.guild-tabs.guild-audit-log-tab-components.copy-id-inline.copy-id-inline.click">
                    {children}
                </span>
            </FocusRing>
        </Tooltip>
    }
}

fn render_user(id: Option<Id>, guild_id: Id) -> Node {
    match id.and_then(|id| users().get_user(id)) {
        Some(user) => jsx! { <ClickableUser user={user} guildId={guild_id} /> },
        None => jsx! {
            <strong data-flx="guild.guild-tabs.guild-audit-log-sentence.render-user.strong">{said(tr!("Unknown user"))}</strong>
        },
    }
}

fn id_text(id: Option<Id>) -> Str {
    id.map(|id| id.to_string().into()).unwrap_or_default()
}

fn render_channel(id: Option<Id>) -> Node {
    let label: Str = match id.and_then(|id| channels().get_channel(id)) {
        Some(channel) => match channel.kind {
            channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT | channel_types::GUILD_LINK => format!("#{}", channel.name.as_deref().unwrap_or_default()).into(),
            _ => channel.name.clone().unwrap_or_default(),
        },
        None => "#deleted-channel".into(),
    };
    jsx! {
        <CopyIdInline id={id_text(id)}>
            <strong data-flx="guild.guild-tabs.guild-audit-log-sentence.render-channel.strong">{label}</strong>
        </CopyIdInline>
    }
}

fn render_role(id: Option<Id>, guild_id: Id) -> Node {
    let label = match id {
        Some(id) if id == guild_id => EVERYONE_MENTION.into(),
        id => id.and_then(|id| guilds().get_guild_role(guild_id, id)).map_or("deleted-role".into(), |role| role.name.clone()),
    };
    jsx! {
        <CopyIdInline id={id_text(id)}>
            <strong data-flx="guild.guild-tabs.guild-audit-log-sentence.render-role.strong">{label}</strong>
        </CopyIdInline>
    }
}

#[component]
pub fn GuildAuditLogSentence(entry: GuildAuditLogEntryResponse, guild_id: Id) -> Node {
    let parts = sentence(&entry).into_iter().map(|part| match part {
        Part::Text(text) => said(text),
        Part::User(id) => render_user(Some(id), guild_id),
        Part::Channel(id) => render_channel(id),
        Part::Role(id) => render_role(id, guild_id),
        Part::Code => jsx! {
            <span className={styles::inlineCode} data-flx="guild.guild-tabs.guild-audit-log-tab-components.inline-code.inline-code" />
        },
    });
    let parts: Vec<Node> = parts.collect();
    jsx! { <>{render_user(entry.user_id, guild_id)}{parts}</> }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(action_type: u32, target: Option<&str>) -> GuildAuditLogEntryResponse {
        GuildAuditLogEntryResponse {
            id: Id(1),
            action_type,
            user_id: Some(Id(7)),
            target_id: target.map(|id| id.to_owned().into()),
            reason: None,
            options: None,
            changes: Vec::new(),
        }
    }

    #[test]
    fn who_changes_their_own_reads_so() {
        assert_eq!(sentence(&entry(actions::MEMBER_ROLE_UPDATE, Some("7"))), [Part::Text(" updated their roles")]);
        assert_eq!(sentence(&entry(actions::MEMBER_ROLE_UPDATE, Some("8"))), [Part::Text(" updated the roles of "), Part::User(Id(8))]);
    }

    #[test]
    fn kinds_and_targets() {
        assert_eq!((get_target_type(actions::BOT_ADD), get_action_kind(actions::BOT_ADD)), (Target::User, ActionKind::Create));
        assert_eq!((get_target_type(actions::MESSAGE_UNPIN), get_action_kind(actions::MESSAGE_UNPIN)), (Target::Message, ActionKind::Delete));
        assert_eq!(get_target_type(actions::CHANNEL_OVERWRITE_UPDATE), Target::Channel);
        assert_eq!(get_target_type(9999), Target::All);
    }
}
