// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/ForwardDefaultDestinations.ts

use base::constants::channel_constants::channel_types;
use base::Id;
use state::search::forward_destination_query::ForwardResultType;
use state::Channel;

const DEFAULT_DESTINATION_LIMIT: usize = 15;
const HISTORY_LIMIT: usize = 8;
const FREQUENT_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ForwardDestination {
    User(Id),
    Channel(Id),
}
impl ForwardDestination {
    fn id(self) -> Id {
        match self {
            Self::User(id) | Self::Channel(id) => id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForwardRowIdentity {
    pub id: Id,
    pub kind: ForwardResultType,
}

pub struct BuildForwardDefaultDestinations<'a> {
    pub frequent_ids: Vec<Id>,
    pub history: Vec<Id>,
    pub accepts: &'a dyn Fn(ForwardRowIdentity) -> bool,
    pub mode: Option<ForwardResultType>,
    pub origin: ForwardDestination,
    pub pinned: &'a [ForwardDestination],
    pub resolve_channel: &'a dyn Fn(Id) -> Option<ForwardRowIdentity>,
    pub resolve_destination: &'a dyn Fn(ForwardDestination) -> Option<ForwardRowIdentity>,
    pub selected: &'a [ForwardDestination],
}

/// Where the message is: the person of a direct message, else the channel.
pub fn resolve_forward_origin(channel_id: Id, channel: Option<&Channel>) -> ForwardDestination {
    let direct = channel.filter(|channel| channel.kind == channel_types::DM);
    direct.and_then(|channel| channel.recipient_ids.first()).map_or(ForwardDestination::Channel(channel_id), |id| ForwardDestination::User(*id))
}

/// What is offered before anything is typed: those chosen, where the person was last, and where often.
pub fn build_forward_default_destinations(ask: BuildForwardDefaultDestinations) -> Vec<ForwardDestination> {
    let pinned = ask.pinned.iter().map(|destination| (ask.resolve_destination)(*destination));
    let history = ask.history.iter().take(HISTORY_LIMIT).map(|id| (ask.resolve_channel)(*id));
    let frequent = ask.frequent_ids.iter().take(FREQUENT_LIMIT).map(|id| (ask.resolve_channel)(*id));
    let rows = pinned.chain(history).chain(frequent).flatten().filter(|row| (ask.accepts)(*row));
    let hidden = (!ask.selected.contains(&ask.origin)).then(|| ask.origin.id());
    match ask.mode {
        Some(mode) => dedupe_rows(rows.filter(|row| row.kind == mode), hidden),
        None => {
            let mut all = dedupe_rows(rows, hidden);
            all.truncate(DEFAULT_DESTINATION_LIMIT);
            all
        }
    }
}

pub fn dedupe_rows(rows: impl Iterator<Item = ForwardRowIdentity>, hidden: Option<Id>) -> Vec<ForwardDestination> {
    let mut seen: Vec<Id> = hidden.into_iter().collect();
    let mut kept = Vec::new();
    for ForwardRowIdentity { id, kind } in rows {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        kept.push(if kind == ForwardResultType::User { ForwardDestination::User(id) } else { ForwardDestination::Channel(id) });
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(id: Id) -> Option<ForwardRowIdentity> {
        Some(ForwardRowIdentity { id, kind: ForwardResultType::TextChannel })
    }
    fn offered(selected: &[ForwardDestination]) -> Vec<ForwardDestination> {
        build_forward_default_destinations(BuildForwardDefaultDestinations {
            frequent_ids: vec![Id(3), Id(2)],
            history: vec![Id(1), Id(2)],
            accepts: &|row| row.id != Id(9),
            mode: None,
            origin: ForwardDestination::Channel(Id(1)),
            pinned: selected,
            resolve_channel: &text,
            resolve_destination: &|to| text(to.id()),
            selected,
        })
    }

    #[test]
    fn the_channel_of_the_message_is_offered_only_once_it_is_chosen() {
        let to = |id| ForwardDestination::Channel(Id(id));
        assert_eq!(offered(&[]), [to(2), to(3)]);
        assert_eq!(offered(&[to(1)]), [to(1), to(2), to(3)]);
    }
}
