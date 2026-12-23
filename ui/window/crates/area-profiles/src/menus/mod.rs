// SPDX-License-Identifier: AGPL-3.0-or-later

//! The menus on a person, and their items for the menus of others.

mod dm_menu_items;
mod guild_member_context_menu;
mod guild_member_menu_items;
pub mod relationship_menu_items;
mod role_menu_items;
mod user_context_menu;
mod user_image_menu_items;
mod user_menu_items;

pub use guild_member_context_menu::GuildMemberContextMenu;
pub use role_menu_items::{use_guild_role_options, RoleCheckboxMenuItem};
pub use user_context_menu::UserContextMenu;
pub use user_image_menu_items::*;

use crate::dm_action_utils::{ask_to_open_blocked_dm, open_dm_channel_or_show_error};
use crate::moderation::{BanMemberModal, KickMemberModal, RemoveTimeoutModal, TimeoutMemberModal};
use base::constants::user_constants::relationship_types;
use guild_member_menu_items::{ChangeNicknameModal, ManageRolesMenuItem};
use relationship_menu_items::*;
use state::guild_members;
use state::slots::{self, MemberShown, MenuFor, PersonAction, PersonActionKind as Action, UserMenuItem, UserMenuItemKind as Kind};
use state::user::nickname_utils::get_nickname;
use ui::commands::modal_commands::{self, modal};
use user_menu_items::*;
use view::prelude::*;

pub fn register() {
    slots::USER_CONTEXT_MENU.fill(|MenuFor { about: user, on_close }| jsx! { <UserContextMenu user={user} onClose={on_close} /> });
    slots::GUILD_MEMBER_CONTEXT_MENU.fill(|MenuFor { about: MemberShown { user, guild, channel, member }, on_close }| jsx! {
        <GuildMemberContextMenu user={user} guildId={guild} channelId={channel} member={member} onClose={on_close} />
    });
    slots::USER_MENU_ITEM.fill(user_menu_item);
    slots::MANAGE_ROLES_MENU_ITEM.fill(|(guild, user)| jsx! { <ManageRolesMenuItem guildId={guild} userId={user} /> });
    slots::PERSON_ACTION.fill(person_action);
}

fn person_action(PersonAction { kind, user, guild }: PersonAction) {
    if kind == Action::Message {
        let (is_blocked, name) = untracked(|| {
            (relationship_type(user.id) == Some(relationship_types::BLOCKED), get_nickname(&user, guild, None))
        });
        if is_blocked {
            ask_to_open_blocked_dm(user.id, name, || {});
        } else {
            view::spawn(open_dm_channel_or_show_error(user.id));
        }
        return;
    }
    let Some(guild) = guild else { return };
    let member = untracked(|| guild_members().get_member(guild, user.id));
    modal_commands::push(modal(move || match (kind, &member) {
        (Action::Timeout, _) => jsx! { <TimeoutMemberModal guildId={guild} targetUser={&user} /> },
        (Action::RemoveTimeout, _) => jsx! { <RemoveTimeoutModal guildId={guild} targetUser={&user} /> },
        (Action::Kick, _) => jsx! { <KickMemberModal guildId={guild} targetUser={&user} /> },
        (Action::Ban, _) => jsx! { <BanMemberModal guildId={guild} targetUser={&user} /> },
        (Action::ChangeNickname, Some(member)) => jsx! { <ChangeNicknameModal guildId={guild} user={&user} member={member} /> },
        (Action::ChangeNickname, None) | (Action::Message, _) => Node::Empty,
    }));
}

fn user_menu_item(asked: UserMenuItem) -> Node {
    let UserMenuItem { kind, user, guild, on_close } = asked.clone();
    match kind {
        Kind::UserProfile => jsx! { <UserProfileMenuItem userId={user.id} guildId={guild} onClose={on_close} /> },
        Kind::MentionUser => jsx! { <MentionUserMenuItem userId={user.id} onClose={on_close} /> },
        Kind::MessageUser => jsx! { <MessageUserMenuItem user={user} onClose={on_close} /> },
        Kind::StartVoiceCall => jsx! { <StartVoiceCallMenuItem user={user} onClose={on_close} /> },
        Kind::StartVideoCall => jsx! { <StartVideoCallMenuItem user={user} onClose={on_close} /> },
        Kind::RemoveFriend => jsx! { <RemoveFriendMenuItem user={user} onClose={on_close} /> },
        Kind::AddNote => jsx! { <AddNoteMenuItem userId={user.id} onClose={on_close} /> },
        Kind::ChangeFriendNickname => jsx! { <ChangeFriendNicknameMenuItem user={user} onClose={on_close} /> },
        Kind::InviteToCommunity => jsx! { <InviteToCommunityMenuItem user={user} onClose={on_close} /> },
        Kind::RelationshipAction => jsx! { <RelationshipActionMenuItem user={user} onClose={on_close} /> },
        Kind::BlockUser => jsx! { <BlockUserMenuItem user={user} onClose={on_close} /> },
        Kind::UnblockUser => jsx! { <UnblockUserMenuItem user={user} onClose={on_close} /> },
        Kind::DebugUser => debug_user(&user, &on_close),
        Kind::ParticipantVolumeSlider | Kind::LocalMuteParticipant | Kind::EntranceSoundListener => {
            slots::VOICE_PARTICIPANT_MENU_ITEM.call(asked)
        }
    }
}

/// Items that Relay leaves out and that draw nothing. Their group stays, as the present window has it.
#[component]
fn LeftOut() -> Node {
    Node::Empty
}
