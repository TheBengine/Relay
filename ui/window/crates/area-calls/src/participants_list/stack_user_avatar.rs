// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/avatars/StackUserAvatar.tsx

use crate::components::voice_participant_display_state::resolve_voice_participant_speaking;
use crate::relay::participants::participants;
use base::Id;
use css::StackUserAvatar as styles;
use shared::avatar_with_presence::AvatarWithPresence;
use ::state::user::nickname_utils::get_nickname;
use ::state::{users, voice_states};
use view::prelude::*;

#[component]
pub fn StackUserAvatar(guild: Id, channel: Id, user_id: Id, #[default(28)] size: u32, class_name: Option<Str>) -> Node {
    let Some(user) = users().get_user(user_id) else { return Node::Empty };
    let states = voice_states().get_all_voice_states_in_channel(Some(guild), channel);
    let speaking = states.iter().filter(|state| state.user_id == user_id).any(|state| {
        let participant = participants().get(user_id, &state.connection_id.cloned().unwrap_or_default());
        resolve_voice_participant_speaking(participant.as_ref(), Some(state), None, false)
    });
    jsx! {
        <AvatarWithPresence user={&user} size={size} speaking={speaking} className={cx![styles::container, class_name]}
            ariaLabel={get_nickname(&user, guild, Some(channel))} />
    }
}
