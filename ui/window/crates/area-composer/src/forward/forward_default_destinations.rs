// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/ForwardDefaultDestinations.ts
// From fluxer_app/src/features/app/components/dialogs/shared/ForwardDestinationSelection.ts

use base::constants::channel_constants::channel_types;
use base::Id;
use state::search::forward_destination_query::ForwardResultType;
use state::Channel;

pub const MAX_FORWARD_DESTINATIONS: usize = 5;
const DEFAULT_DESTINATION_LIMIT: usize = 15;
const HISTORY_LIMIT: usize = 8;
const FREQUENT_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForwardDestination {
    User(Id),
    Channel(Id),
}

impl ForwardDestination {
    pub fn id(self) -> Id {
        match self {
            Self::User(id) | Self::Channel(id) => id,
        }
    }

    pub fn key(self) -> String {
        match self {
            Self::User(id) => format!("user/{id}"),
            Self::Channel(id) => format!("channel/{id}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForwardRow {
    pub id: Id,
    pub kind: ForwardResultType,
}

impl ForwardRow {
    fn destination(self) -> ForwardDestination {
        match self.kind {
            ForwardResultType::User => ForwardDestination::User(self.id),
            _ => ForwardDestination::Channel(self.id),
        }
    }
}

/// None: as many are chosen as may be.
pub fn toggle_forward_destination(selected: &[ForwardDestination], destination: ForwardDestination) -> Option<Vec<ForwardDestination>> {
    if selected.contains(&destination) {
        return Some(selected.iter().copied().filter(|entry| *entry != destination).collect());
    }
    (selected.len() < MAX_FORWARD_DESTINATIONS).then(|| [&[destination], selected].concat())
}

pub fn resolve_forward_origin(channel_id: Id, channel: Option<&Channel>) -> ForwardDestination {
    let recipient = channel.filter(|channel| channel.kind == channel_types::DM).and_then(|channel| channel.recipient_ids.first());
    recipient.map_or(ForwardDestination::Channel(channel_id), |id| ForwardDestination::User(*id))
}

pub struct ForwardDefaults<'a> {
    /// What was chosen when the text last changed: it stays on top.
    pub pinned: Vec<Option<ForwardRow>>,
    pub history: Vec<Option<ForwardRow>>,
    pub frequent: Vec<Option<ForwardRow>>,
    pub accepts: &'a dyn Fn(ForwardRow) -> bool,
    pub mode: Option<ForwardResultType>,
    /// Where the message stands: not offered unless it is chosen.
    pub origin: ForwardDestination,
    pub selected: &'a [ForwardDestination],
}

pub fn build_forward_default_destinations(asked: ForwardDefaults) -> Vec<ForwardDestination> {
    let ForwardDefaults { pinned, history, frequent, accepts, mode, origin, selected } = asked;
    let history = history.into_iter().take(HISTORY_LIMIT);
    let candidates = pinned.into_iter().chain(history).chain(frequent.into_iter().take(FREQUENT_LIMIT));
    let rows = candidates.flatten().filter(|row| accepts(*row) && mode.is_none_or(|mode| row.kind == mode));
    let hidden = (!selected.contains(&origin)).then(|| origin.id());
    let mut rows = dedupe_rows(rows, hidden);
    if mode.is_none() {
        rows.truncate(DEFAULT_DESTINATION_LIMIT);
    }
    rows
}

pub fn dedupe_rows(rows: impl Iterator<Item = ForwardRow>, hidden: Option<Id>) -> Vec<ForwardDestination> {
    let mut seen: Vec<Id> = hidden.into_iter().collect();
    let mut deduped = Vec::new();
    for row in rows {
        if !seen.contains(&row.id) {
            seen.push(row.id);
            deduped.push(row.destination());
        }
    }
    deduped
}

#[cfg(test)]
mod tests {
    use super::*;
    use ForwardDestination::{Channel as C, User as U};

    fn row(id: u64, kind: ForwardResultType) -> Option<ForwardRow> {
        Some(ForwardRow { id: Id(id), kind })
    }

    #[test]
    fn five_at_most() {
        let five: Vec<_> = (1..=5).map(|id| C(Id(id))).collect();
        assert_eq!(toggle_forward_destination(&five, U(Id(9))), None);
        assert_eq!(toggle_forward_destination(&five, C(Id(1))).map(|left| left.len()), Some(4));
        assert_eq!(toggle_forward_destination(&five[..1], U(Id(1))), Some(vec![U(Id(1)), C(Id(1))]));
    }

    #[test]
    fn hides_where_it_came_from() {
        let build = |selected: &[ForwardDestination], mode| {
            build_forward_default_destinations(ForwardDefaults {
                pinned: vec![],
                history: vec![row(1, ForwardResultType::TextChannel), None, row(2, ForwardResultType::User)],
                frequent: vec![row(2, ForwardResultType::User), row(3, ForwardResultType::GroupDm)],
                accepts: &|_| true,
                mode,
                origin: C(Id(1)),
                selected,
            })
        };
        assert_eq!(build(&[], None), [U(Id(2)), C(Id(3))]);
        assert_eq!(build(&[C(Id(1))], None), [C(Id(1)), U(Id(2)), C(Id(3))]);
        assert_eq!(build(&[], Some(ForwardResultType::GroupDm)), [C(Id(3))]);
    }
}
