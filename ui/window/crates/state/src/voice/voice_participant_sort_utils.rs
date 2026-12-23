// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceParticipantSortUtils.ts

use crate::user::nickname_utils;
use crate::users;
use base::{Id, Str};
use std::cmp::Ordering;
use std::collections::HashMap;

struct Entry {
    display_name: Str,
    join_order: u32,
    has_resolved_display_name: bool,
}

/// The names people had when they came, so that nobody moves in the list while it is looked at.
#[derive(Default)]
pub struct VoiceParticipantSortSnapshot {
    entries: HashMap<Str, Entry>,
    next_join_order: u32,
}

fn get_user_display_name(user: Id, guild: Option<Id>, channel: Option<Id>) -> Str {
    users().get_user(user).map_or(Str::default(), |user| nickname_utils::get_nickname(&user, guild, channel))
}

fn compare_names(a: &str, b: &str) -> Ordering {
    if cfg!(target_arch = "wasm32") {
        base::time::compare(a, b, "", r#"{"numeric":true,"sensitivity":"base","usage":"sort"}"#)
    } else {
        a.to_lowercase().cmp(&b.to_lowercase())
    }
}

impl VoiceParticipantSortSnapshot {
    /// Those who left are forgotten, those who came get their place.
    pub fn sync(&mut self, members: &[(Str, Id)], guild: Option<Id>, channel: Option<Id>) {
        self.entries.retain(|known, _| members.iter().any(|(key, _)| key == known));
        for (key, user) in members.iter().filter(|(key, _)| !key.is_empty()) {
            let resolved = get_user_display_name(*user, guild, channel);
            if let Some(known) = self.entries.get_mut(key) {
                if !known.has_resolved_display_name && !resolved.is_empty() {
                    known.display_name = resolved;
                    known.has_resolved_display_name = true;
                }
                continue;
            }
            let has_resolved_display_name = !resolved.is_empty();
            let display_name = if has_resolved_display_name { resolved } else { format!("~{user}").into() };
            self.entries.insert(key.clone(), Entry { display_name, join_order: self.next_join_order, has_resolved_display_name });
            self.next_join_order += 1;
        }
    }

    pub fn compare(&self, left: &(Str, Id), right: &(Str, Id)) -> Ordering {
        let by_entry = match (self.entries.get(&left.0), self.entries.get(&right.0)) {
            (Some(a), Some(b)) => compare_names(&a.display_name, &b.display_name).then(a.join_order.cmp(&b.join_order)),
            _ => Ordering::Equal,
        };
        by_entry.then_with(|| left.1.to_string().cmp(&right.1.to_string())).then_with(|| left.0.cmp(&right.0))
    }
}

/// `member`: the key of a place in the list, and whose it is.
pub fn sort_voice_participant_items_with_snapshot<T>(
    items: Vec<T>,
    snapshot: &mut VoiceParticipantSortSnapshot,
    guild: Option<Id>,
    channel: Option<Id>,
    member: impl Fn(&T) -> (Str, Id),
) -> Vec<T> {
    let mut sortable: Vec<((Str, Id), T)> = items.into_iter().map(|item| (member(&item), item)).collect();
    let members: Vec<(Str, Id)> = sortable.iter().map(|(member, _)| member.clone()).collect();
    snapshot.sync(&members, guild, channel);
    sortable.sort_by(|(left, _), (right, _)| snapshot.compare(left, right));
    sortable.into_iter().map(|(_, item)| item).collect()
}
