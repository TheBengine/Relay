// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useSidebarVoiceSummary.ts, without stages.

use crate::awaiting::rail_items::{can_in_channel, sort_voice_participants, ParticipantSortSnapshot, VoiceStates};
use crate::layout::sidebar_nav::voice_badge::VoiceBadgeActivity;
use base::perm::Permissions;
use base::wire::VoiceState;
use base::Id;
use state::{channels, users, User};
use std::collections::HashSet;
use std::rc::Rc;
use view::use_ref;

/// Everybody in the community, or only in one channel.
pub enum SidebarVoiceSummaryInput {
    Guild { guild: Id, voice_states: Rc<[(Id, VoiceStates)]> },
    Channel { channel: Id, voice_states: VoiceStates },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SidebarVoiceRowKey {
    Voice,
    Screenshare,
}
impl SidebarVoiceRowKey {
    pub fn as_str(self) -> &'static str {
        match self {
            SidebarVoiceRowKey::Voice => "voice",
            SidebarVoiceRowKey::Screenshare => "screenshare",
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct SidebarVoiceRow {
    pub key: SidebarVoiceRowKey,
    pub users: Vec<Rc<User>>,
}

#[derive(Clone, PartialEq, Default)]
pub struct SidebarVoiceSummary {
    pub voice_rows: Vec<SidebarVoiceRow>,
    pub has_voice_activity: bool,
    pub badge_activity: Option<VoiceBadgeActivity>,
}

fn resolve_voice_badge_activity(has_voice_activity: bool, has_screenshare: bool, has_video: bool) -> Option<VoiceBadgeActivity> {
    has_voice_activity.then_some(if has_screenshare {
        VoiceBadgeActivity::Screenshare
    } else if has_video {
        VoiceBadgeActivity::Video
    } else {
        VoiceBadgeActivity::Voice
    })
}

/// Everybody once: under the first place they are found in.
#[derive(Default)]
pub(crate) struct Collector {
    seen: HashSet<Id>,
    pub voice_users: Vec<Rc<User>>,
    pub streaming_users: Vec<Rc<User>>,
    pub has_screenshare: bool,
    pub has_video: bool,
}
impl Collector {
    pub fn collect(&mut self, voice_states: &[Rc<VoiceState>]) {
        for voice_state in voice_states {
            let is_screensharing = voice_state.self_stream.or(false);
            self.has_screenshare |= is_screensharing;
            self.has_video |= voice_state.self_video.or(false);
            if self.seen.contains(&voice_state.user_id) {
                continue;
            }
            let Some(user) = users().get_user(voice_state.user_id) else { continue };
            self.seen.insert(user.id);
            if is_screensharing {
                self.streaming_users.push(user);
            } else {
                self.voice_users.push(user);
            }
        }
    }
    fn collect_by_channel(&mut self, voice_states: &[(Id, VoiceStates)]) {
        for (channel, states) in voice_states {
            let shown = channels()
                .get_channel(*channel)
                .is_some_and(|channel| !channel.is_stage() && can_in_channel(Permissions::VIEW_CHANNEL, &channel));
            if shown {
                self.collect(states);
            }
        }
    }
}

pub fn use_sidebar_voice_summary(input: &SidebarVoiceSummaryInput) -> SidebarVoiceSummary {
    let voice_sort = use_ref(ParticipantSortSnapshot::default);
    let streaming_sort = use_ref(ParticipantSortSnapshot::default);
    let (guild, channel, is_empty) = match input {
        SidebarVoiceSummaryInput::Guild { guild, voice_states } => (Some(*guild), None, voice_states.is_empty()),
        SidebarVoiceSummaryInput::Channel { channel, voice_states } => (None, Some(*channel), voice_states.is_empty()),
    };
    if is_empty {
        voice_sort.set(ParticipantSortSnapshot::default());
        streaming_sort.set(ParticipantSortSnapshot::default());
        return SidebarVoiceSummary::default();
    }
    let mut collector = Collector::default();
    match input {
        SidebarVoiceSummaryInput::Guild { voice_states, .. } => collector.collect_by_channel(voice_states),
        SidebarVoiceSummaryInput::Channel { voice_states, .. } => collector.collect(voice_states),
    }
    let voice_users = sort_voice_participants(collector.voice_users, voice_sort, guild, channel);
    let streaming_users = sort_voice_participants(collector.streaming_users, streaming_sort, guild, channel);
    let voice_rows: Vec<SidebarVoiceRow> =
        [(SidebarVoiceRowKey::Voice, voice_users), (SidebarVoiceRowKey::Screenshare, streaming_users)]
            .into_iter()
            .filter(|(_, users)| !users.is_empty())
            .map(|(key, users)| SidebarVoiceRow { key, users })
            .collect();
    let has_voice_activity = !voice_rows.is_empty();
    let badge_activity = resolve_voice_badge_activity(has_voice_activity, collector.has_screenshare, collector.has_video);
    SidebarVoiceSummary { voice_rows, has_voice_activity, badge_activity }
}
