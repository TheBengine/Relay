// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/GuildMemberContextMenu.tsx

use super::guild_member_menu_items::*;
use super::relationship_menu_items::*;
use super::user_menu_items::*;
use crate::moderation::{BanMemberModal, KickMemberModal, RemoveTimeoutModal, TimeoutMemberModal};
use base::constants::user_constants::relationship_types;
use base::perm::Permissions;
use base::{tr, Id};
use state::guild::guild_moderation_capability_utils::use_guild_member_moderation_capabilities;
use state::permissions::permission::On;
use state::{channels, guild_members, permission, user_settings, users, GuildMember, Message, User};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{BanMemberIcon, KickMemberIcon, TimeoutIcon};
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::modal_commands::{self, modal};
use view::prelude::*;

#[component]
pub fn GuildMemberContextMenu(
    user: Rc<User>,
    guild_id: Id,
    channel_id: Option<Id>,
    member: Option<Rc<GuildMember>>,
    message: Option<Rc<Message>>,
    on_close: Callback,
) -> Node {
    let user_id = user.id;
    let is_current_user = users().current_user_id() == Some(user_id);
    let member = member.or_else(|| guild_members().get_member(guild_id, user_id));
    let can_mention = channel_id.is_some_and(|id| channels().get_channel(id).is_some())
        && permission().can(Permissions::SEND_MESSAGES, On::either(channel_id, Some(guild_id)));
    let may = use_guild_member_moderation_capabilities(Some(guild_id), &user, is_current_user, member.as_deref());
    let has_roles = may.guild.as_ref().is_some_and(|guild| guild.roles.values().any(|role| !role.is_everyone()));
    let can_manage_roles = permission().can(Permissions::MANAGE_ROLES, On::Guild(guild_id));
    let has_visible_roles = has_roles && member.as_ref().is_some_and(|member| can_manage_roles || !member.roles.is_empty());
    let has_moderation_actions = (may.can_timeout || may.can_kick) && member.is_some() || may.can_ban;
    let is_timed_out = member.as_ref().is_some_and(|member| member.is_timed_out());
    let is_blocked = relationship_type(user_id) == Some(relationship_types::BLOCKED);
    let is_other_person = !is_current_user && !user.bot;
    let (user, on_close) = (&user, &on_close);
    let opens = |window: fn(Id, &Rc<User>) -> Node| {
        let (user, on_close) = (user.clone(), on_close.clone());
        move || {
            on_close.run();
            modal_commands::push(modal(with!((user) move || window(guild_id, &user))));
        }
    };
    let timeout = if is_timed_out {
        opens(|guild_id, user| jsx! { <RemoveTimeoutModal guildId={guild_id} targetUser={user} /> })
    } else {
        opens(|guild_id, user| jsx! { <TimeoutMemberModal guildId={guild_id} targetUser={user} /> })
    };
    let kick = opens(|guild_id, user| jsx! { <KickMemberModal guildId={guild_id} targetUser={user} /> });
    let ban = opens(|guild_id, user| jsx! { <BanMemberModal guildId={guild_id} targetUser={user} /> });
    let timeout_icon = jsx! { <TimeoutIcon size={16} data-flx="ui.action-menu.guild-member-context-menu.timeout-icon" /> };
    let kick_icon = jsx! { <KickMemberIcon size={16} data-flx="ui.action-menu.guild-member-context-menu.kick-member-icon" /> };
    let ban_icon = jsx! { <BanMemberIcon size={16} data-flx="ui.action-menu.guild-member-context-menu.ban-member-icon" /> };
    let debug_member = |member: &Rc<GuildMember>| {
        let record = serde_json::to_value(member.to_wire()).unwrap_or_default();
        jsx! {
            <DebugMenuItem text={tr!("Debug member")} label={tr!("Community member record")} title={tr!("Community member debug")}
                record={record} onClose={on_close} />
        }
    };
    let developer_mode = user_settings().developer_mode();
    jsx! {
        <>
            <MenuGroup>
                <UserProfileMenuItem userId={user_id} guildId={guild_id} onClose={on_close} />
                {can_mention.then(|| jsx! { <MentionUserMenuItem userId={user_id} onClose={on_close} /> })}
                {(!is_current_user).then(|| jsx! { <MessageUserMenuItem user={user} onClose={on_close} /> })}
                {is_other_person.then(|| jsx! { <StartVoiceCallMenuItem user={user} onClose={on_close} /> })}
                {(!is_current_user).then(|| jsx! { <AddNoteMenuItem userId={user_id} onClose={on_close} /> })}
                <ChangeFriendNicknameMenuItem user={user} onClose={on_close} />
            </MenuGroup>
            <MenuGroup>
                {member.as_ref().filter(|_| may.can_manage_nicknames).map(|member| jsx! {
                    <ChangeNicknameMenuItem guildId={guild_id} user={user} member={member} onClose={on_close} />
                })}
                {is_other_person.then(|| jsx! { <InviteToCommunityMenuItem user={user} onClose={on_close} /> })}
                {is_other_person.then(|| jsx! { <RelationshipActionMenuItem user={user} onClose={on_close} /> })}
            </MenuGroup>
            {(!is_current_user).then(|| jsx! {
                <MenuGroup>
                    {message.as_ref().map(|message| jsx! { <ReportMessageMenuItem message={message} onClose={on_close} /> })}
                    <ReportUserProfileMenuItem user={user} guildId={guild_id} onClose={on_close} />
                    {if is_blocked {
                        jsx! { <UnblockUserMenuItem user={user} onClose={on_close} /> }
                    } else {
                        jsx! { <BlockUserMenuItem user={user} onClose={on_close} /> }
                    }}
                </MenuGroup>
            })}
            {get_removable_thread(guild_id, channel_id, user_id).map(|thread| jsx! {
                <MenuGroup><RemoveFromThreadMenuItem thread={thread} userId={user_id} onClose={on_close} /></MenuGroup>
            })}
            {has_moderation_actions.then(|| jsx! {
                <MenuGroup>
                    {(may.can_timeout && member.is_some()).then(|| jsx! {
                        <MenuItem icon={timeout_icon} onClick={timeout} danger={!is_timed_out}>
                            {if is_timed_out { tr!("Remove timeout") } else { tr!("Timeout") }}
                        </MenuItem>
                    })}
                    {may.can_kick.then(|| jsx! { <MenuItem icon={kick_icon} onClick={kick} danger={true}>{tr!("Kick member")}</MenuItem> })}
                    {may.can_ban.then(|| jsx! { <MenuItem icon={ban_icon} onClick={ban} danger={true}>{tr!("Ban member")}</MenuItem> })}
                </MenuGroup>
            })}
            {has_visible_roles.then(|| jsx! { <MenuGroup><ManageRolesMenuItem guildId={guild_id} userId={user_id} /></MenuGroup> })}
            <MenuGroup>
                {developer_mode.then(|| debug_user(user, on_close))}
                {member.as_ref().filter(|_| developer_mode).map(debug_member)}
                <super::LeftOut />
            </MenuGroup>
        </>
    }
}
