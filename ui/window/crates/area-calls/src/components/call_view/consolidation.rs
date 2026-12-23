// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceParticipantConsolidation.ts

use super::tracks::TrackRef;
use crate::relay::participants::VideoSource;
use base::{Id, Str};

/// One tile of the grid.
#[derive(Clone, PartialEq, Debug)]
pub struct GridEntry {
    pub key: Str,
    pub track: TrackRef,
    /// Other connections of this person that have no tile.
    pub hidden_connection_count: usize,
    pub device_connection_count: usize,
    pub is_device_group_expanded: bool,
    pub is_device_group_primary: bool,
    pub user: Option<Id>,
}

impl GridEntry {
    pub fn of_track(track: &TrackRef) -> Self {
        Self {
            key: track.key(),
            track: track.clone(),
            hidden_connection_count: 0,
            device_connection_count: 1,
            is_device_group_expanded: false,
            is_device_group_primary: false,
            user: None,
        }
    }
}

struct Group<'a> {
    user: Id,
    connections: Vec<&'a Str>,
    tracks: Vec<&'a TrackRef>,
}

/// A person with several connections gets one tile, plus one for each picture, until the group is opened.
pub fn consolidate_voice_grid_tracks(tracks: &[TrackRef], expanded_users: &[Id]) -> Vec<GridEntry> {
    let mut groups: Vec<Group> = Vec::new();
    for track in tracks {
        let (user, connection) = (track.participant.user, &track.participant.connection);
        let at = groups.iter().position(|group| group.user == user).unwrap_or_else(|| {
            groups.push(Group { user, connections: Vec::new(), tracks: Vec::new() });
            groups.len() - 1
        });
        if let Some(group) = groups.get_mut(at) {
            if !group.connections.contains(&connection) {
                group.connections.push(connection);
            }
            group.tracks.push(track);
        }
    }
    let mut entries = Vec::new();
    for group in groups {
        let total = group.connections.len();
        let entry = |track: &TrackRef, hidden: usize| GridEntry {
            hidden_connection_count: hidden,
            device_connection_count: total,
            user: Some(group.user),
            ..GridEntry::of_track(track)
        };
        let is_expanded = expanded_users.contains(&group.user);
        if total <= 1 || is_expanded {
            let opened = is_expanded && total > 1;
            entries.extend(group.tracks.iter().enumerate().map(|(at, track)| GridEntry {
                is_device_group_expanded: opened,
                is_device_group_primary: opened && at == 0,
                ..entry(track, 0)
            }));
            continue;
        }
        let active: Vec<&TrackRef> = group.tracks.iter().copied().filter(|track| track.published || track.source == VideoSource::ScreenShare).collect();
        if active.is_empty() {
            entries.extend(group.tracks.first().map(|track| entry(track, total - 1)));
            continue;
        }
        let shown = group.connections.iter().filter(|id| active.iter().any(|track| track.participant.connection == ***id)).count();
        entries.extend(active.iter().enumerate().map(|(at, track)| entry(track, if at == 0 { total - shown } else { 0 })));
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay::participants::CallParticipant;

    fn track(user: u64, connection: &'static str, published: bool) -> TrackRef {
        let participant = CallParticipant {
            identity: format!("user_{user}_{connection}").into(),
            user: Id(user),
            connection: connection.into(),
            is_local: false,
            muted: false,
            camera: published,
            screen_share: false,
        };
        TrackRef { participant, source: VideoSource::Camera, published }
    }

    #[test]
    fn devices_of_one_person_share_a_tile() {
        let tracks = [track(1, "a", false), track(2, "x", false), track(1, "b", false), track(1, "c", false)];
        let entries = consolidate_voice_grid_tracks(&tracks, &[]);
        assert_eq!(entries.iter().map(|it| it.hidden_connection_count).collect::<Vec<_>>(), [2, 0]);
        let opened = consolidate_voice_grid_tracks(&tracks, &[Id(1)]);
        assert_eq!(opened.len(), 4);
        assert!(opened[0].is_device_group_primary && !opened[1].is_device_group_primary);
        let with_picture = [track(1, "a", false), track(1, "b", true)];
        let entries = consolidate_voice_grid_tracks(&with_picture, &[]);
        assert_eq!((entries.len(), entries[0].hidden_connection_count), (1, 1));
        assert!(entries[0].track.published);
    }
}
