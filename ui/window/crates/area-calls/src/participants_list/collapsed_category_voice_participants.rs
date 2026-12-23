// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/CollapsedCategoryVoiceParticipants.tsx

use super::StackUserAvatar;
use base::Id;
use css::CollapsedCategoryVoiceParticipants as styles;
use shared::avatar_stack::AvatarStack;
use shared::controls::voice_channel_icon;
use std::rc::Rc;
use ::state::voice::voice_participant_sort_utils::{sort_voice_participant_items_with_snapshot, VoiceParticipantSortSnapshot};
use ::state::{users, voice_states, User};
use view::prelude::*;

/// Everybody in these channels once, with the first channel they are in, in the order of their names.
fn use_people_in_calls(guild: Id, channels: &[Id], sort_channel: Option<Id>) -> Vec<(Rc<User>, Id)> {
    let snapshot = use_ref(VoiceParticipantSortSnapshot::default);
    let mut found: Vec<(Id, Id)> = Vec::new();
    for channel in channels {
        for state in voice_states().get_all_voice_states_in_channel(Some(guild), *channel).iter() {
            if !found.iter().any(|(user, _)| *user == state.user_id) {
                found.push((state.user_id, *channel));
            }
        }
    }
    let sorted = snapshot.update(|snapshot| {
        sort_voice_participant_items_with_snapshot(found, snapshot, Some(guild), sort_channel, |(user, _)| (user.to_string().into(), *user))
    });
    sorted.into_iter().filter_map(|(user, channel)| Some((users().get_user(user)?, channel))).collect()
}

fn stack(guild: Id, channel: Option<Id>, people: Vec<(Rc<User>, Id)>) -> Node {
    let users: Vec<_> = people.iter().map(|(user, _)| user.clone()).collect();
    let render = Callback::new(move |(user, size, _): (Rc<User>, u32, usize)| {
        let Some((_, channel)) = people.iter().find(|(other, _)| other.id == user.id) else { return Node::Empty };
        jsx! { <StackUserAvatar guild={guild} channel={*channel} userId={user.id} size={size} /> }
    });
    jsx! { <AvatarStack size={28} maxVisible={5} users={users} guildId={guild} channelId={channel} renderAvatar={render} /> }
}

/// Those in the calls of a category that is folded up.
#[component]
pub fn CollapsedCategoryVoiceParticipants(guild: Id, voice_channels: Vec<Id>) -> Node {
    let people = use_people_in_calls(guild, &voice_channels, None);
    if people.is_empty() {
        return Node::Empty;
    }
    jsx! {
        <div className={styles::container} data-flx="app.collapsed-category-voice-participants.container">
            {voice_channel_icon(styles::icon, "app.collapsed-category-voice-participants.icon")}
            {stack(guild, None, people)}
        </div>
    }
}

/// Those in one call whose list is folded up.
#[component]
pub fn CollapsedChannelAvatarStack(guild: Id, channel: Id) -> Node {
    let people = use_people_in_calls(guild, &[channel], Some(channel));
    jsx! {
        <div className={styles::channelContainer}
            data-flx="app.collapsed-category-voice-participants.collapsed-channel-avatar-stack.channel-container">
            {stack(guild, Some(channel), people)}
        </div>
    }
}
