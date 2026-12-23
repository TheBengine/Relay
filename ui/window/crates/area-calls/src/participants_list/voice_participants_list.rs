// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/VoiceParticipantsList.tsx

use super::grouped_voice_participant::GroupedVoiceParticipant;
use super::voice_participant_item::VoiceParticipantItem;
use crate::engine::connection::connection;
use base::wire::VoiceState;
use base::Id;
use css::VoiceParticipantsList as styles;
use std::rc::Rc;
use ::state::voice::voice_participant_sort_utils::{sort_voice_participant_items_with_snapshot, VoiceParticipantSortSnapshot};
use ::state::{users, voice_states};
use view::prelude::*;

/// The people in a voice channel, one row for each; somebody there with several devices has them in the row.
#[component]
pub fn VoiceParticipantsList(guild: Id, channel: Id) -> Node {
    let snapshot = use_ref(VoiceParticipantSortSnapshot::default);
    let me = users().current_user_id();
    let own_connection = connection().connection_id();
    let mut grouped: Vec<(Id, Vec<Rc<VoiceState>>)> = Vec::new();
    for state in voice_states().get_all_voice_states_in_channel(Some(guild), channel).iter() {
        match grouped.iter_mut().find(|(user, _)| *user == state.user_id) {
            Some((_, states)) => states.push(state.clone()),
            None => grouped.push((state.user_id, vec![state.clone()])),
        }
    }
    let sorted = snapshot.update(|snapshot| {
        sort_voice_participant_items_with_snapshot(grouped, snapshot, Some(guild), Some(channel), |(user, _)| (user.to_string().into(), *user))
    });
    let rows: Vec<Node> = sorted
        .into_iter()
        .filter_map(|(id, states)| {
            let user = users().get_user(id)?;
            let is_current_user = me == Some(id);
            Some(match states.as_slice() {
                [state] => jsx! {
                    <VoiceParticipantItem key={id} user={user} voiceState={state.clone()} guild={guild} isCurrentUser={is_current_user}
                        isCurrentUserConnection={is_current_user && state.connection_id.cloned() == own_connection && own_connection.is_some()} />
                },
                _ => jsx! { <GroupedVoiceParticipant key={id} user={user} voiceStates={states} guild={guild} /> },
            })
        })
        .collect();
    if rows.is_empty() {
        return Node::Empty;
    }
    jsx! { <div className={styles::container} data-flx="app.voice-participants-list.container">{rows}</div> }
}
