// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/SyncedPreferencesEngine.ts

use super::preferences::FIELDS;
use super::proto::{Message, Reader};
use super::SyncedPreferences;
use std::collections::{BTreeMap, BTreeSet};

/// The name of a field in the source: `privacy`.
pub type SyncedPreferencesField = &'static str;

pub fn synced_preferences_fields() -> impl Iterator<Item = SyncedPreferencesField> {
    FIELDS.iter().map(|(_, name)| *name)
}

/// The same name for as long as the page lives, if there is such a field.
pub fn synced_preferences_field(name: &str) -> Option<SyncedPreferencesField> {
    synced_preferences_fields().find(|field| *field == name)
}

fn field_number(field: SyncedPreferencesField) -> Option<u32> {
    FIELDS.iter().find(|(_, name)| *name == field).map(|(number, _)| *number)
}

fn field_name(number: u32) -> Option<SyncedPreferencesField> {
    FIELDS.iter().find(|(known, _)| *known == number).map(|(_, name)| *name)
}

/// The bytes of each field at the top, in their order.
fn parse_top_level_field_chunks(bytes: &[u8]) -> Vec<(u32, &[u8])> {
    let mut chunks = Vec::new();
    let mut from = Reader::new(bytes);
    while from.at() < bytes.len() {
        let start = from.at();
        let Ok((number, wire)) = from.tag() else { break };
        if from.skip(number, wire).is_err() {
            break;
        }
        chunks.extend(bytes.get(start..from.at()).map(|chunk| (number, chunk)));
    }
    chunks
}

type Chunks<'a> = BTreeMap<u32, Vec<&'a [u8]>>;

fn index_field_chunks(bytes: &[u8]) -> Chunks<'_> {
    let mut fields = Chunks::new();
    for (number, chunk) in parse_top_level_field_chunks(bytes) {
        fields.entry(number).or_default().push(chunk);
    }
    fields
}

/// `target` with one field as `source` has it.
fn replace_field(target: &[u8], source: &[u8], field: u32) -> Vec<u8> {
    let source: Vec<u8> = parse_top_level_field_chunks(source).into_iter().filter(|(number, _)| *number == field).flat_map(|(_, chunk)| chunk).copied().collect();
    let mut out = Vec::with_capacity(target.len() + source.len());
    let mut inserted = false;
    for (number, chunk) in parse_top_level_field_chunks(target) {
        if number != field {
            out.extend_from_slice(chunk);
        } else if !std::mem::replace(&mut inserted, true) {
            out.extend_from_slice(&source);
        }
    }
    if !inserted {
        out.extend_from_slice(&source);
    }
    out
}

fn changed_field_numbers(left: &[u8], right: &[u8]) -> Vec<u32> {
    let (left, right) = (index_field_chunks(left), index_field_chunks(right));
    let numbers: BTreeSet<u32> = left.keys().chain(right.keys()).copied().collect();
    numbers.into_iter().filter(|field| left.get(field) != right.get(field)).collect()
}

pub fn preferences_to_bytes(preferences: &SyncedPreferences) -> Vec<u8> {
    preferences.to_binary()
}

pub fn changed_synced_preference_fields(left: &SyncedPreferences, right: &SyncedPreferences) -> Vec<SyncedPreferencesField> {
    changed_field_numbers(&left.to_binary(), &right.to_binary()).into_iter().filter_map(field_name).collect()
}

pub fn synced_preferences_equal(left: &SyncedPreferences, right: &SyncedPreferences) -> bool {
    changed_field_numbers(&left.to_binary(), &right.to_binary()).is_empty()
}

/// Answers all preferences with the one field laid together, or `None` to keep what is here.
pub type MergeSettled<'a> = &'a dyn Fn(SyncedPreferencesField, &SyncedPreferences, &SyncedPreferences) -> Option<SyncedPreferences>;

pub struct MergeArgs<'a> {
    pub local: &'a SyncedPreferences,
    pub incoming: &'a SyncedPreferences,
    /// Changed here and not saved yet.
    pub protected_fields: &'a [SyncedPreferencesField],
    /// Saved a moment ago: what arrives may be older.
    pub recently_acked_fields: &'a [SyncedPreferencesField],
    pub in_flight: Option<&'a SyncedPreferences>,
    pub sync_in_flight: bool,
    pub merge_settled: Option<MergeSettled<'a>>,
}

#[derive(Debug, PartialEq)]
pub struct Merged {
    pub merged: SyncedPreferences,
    pub wire: SyncedPreferences,
    pub dirty_fields: Vec<SyncedPreferencesField>,
}

pub fn merge_incoming_synced_preferences(args: MergeArgs<'_>) -> Merged {
    let local_bytes = args.local.to_binary();
    let incoming_bytes = args.incoming.to_binary();
    let in_flight_bytes = args.in_flight.map(Message::to_binary);
    let numbers = |fields: &[SyncedPreferencesField]| fields.iter().filter_map(|field| field_number(field)).collect::<BTreeSet<u32>>();
    let (protected, acked) = (numbers(args.protected_fields), numbers(args.recently_acked_fields));
    let local_fields = index_field_chunks(&local_bytes);
    let incoming_fields = index_field_chunks(&incoming_bytes);
    let in_flight_fields = in_flight_bytes.as_deref().map(index_field_chunks).unwrap_or_default();
    let mut merged = incoming_bytes.clone();
    let mut wire = incoming_bytes.clone();
    let mut dirty = Vec::new();
    let all: BTreeSet<u32> = local_fields.keys().chain(incoming_fields.keys()).chain(in_flight_fields.keys()).copied().collect();
    for field in all {
        if protected.contains(&field) {
            merged = replace_field(&merged, &local_bytes, field);
            continue;
        }
        if acked.contains(&field) && incoming_fields.get(&field) != local_fields.get(&field) {
            let settled = match (field_name(field), args.merge_settled) {
                (Some(name), Some(merge)) => merge(name, args.local, args.incoming),
                _ => None,
            };
            let settled_bytes = settled.map(|settled| settled.to_binary());
            let settled_fields = settled_bytes.as_deref().map(index_field_chunks);
            match (&settled_bytes, &settled_fields) {
                (Some(bytes), Some(fields)) if fields.get(&field) != local_fields.get(&field) => {
                    if fields.get(&field) != incoming_fields.get(&field) {
                        merged = replace_field(&merged, bytes, field);
                        dirty.push(field);
                    }
                }
                _ => {
                    merged = replace_field(&merged, &local_bytes, field);
                    wire = replace_field(&wire, &local_bytes, field);
                }
            }
            continue;
        }
        if args.sync_in_flight && in_flight_bytes.is_some() && incoming_fields.get(&field) != in_flight_fields.get(&field) {
            dirty.push(field);
        }
    }
    // They were written here, so they can be read.
    Merged {
        merged: SyncedPreferences::from_binary(&merged).unwrap_or_default(),
        wire: SyncedPreferences::from_binary(&wire).unwrap_or_default(),
        dirty_fields: dirty.into_iter().filter_map(field_name).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::preferences::{ChatInputSettings, PrivacyPreferences, SudoPromptState};
    use super::*;
    use std::rc::Rc;

    fn with(privacy: Option<bool>, sanitize_urls: bool) -> SyncedPreferences {
        let privacy = privacy.map(|hide| Rc::new(PrivacyPreferences { disable_stream_previews: hide, ..Default::default() }));
        SyncedPreferences { privacy, sanitize_urls, ..Default::default() }
    }
    fn args<'a>(local: &'a SyncedPreferences, incoming: &'a SyncedPreferences) -> MergeArgs<'a> {
        MergeArgs { local, incoming, protected_fields: &[], recently_acked_fields: &[], in_flight: None, sync_in_flight: false, merge_settled: None }
    }

    #[test]
    fn what_changed() {
        assert_eq!(changed_synced_preference_fields(&with(Some(true), true), &with(None, false)), ["privacy", "sanitizeUrls"]);
        assert!(changed_synced_preference_fields(&with(Some(false), false), &with(None, false)) == ["privacy"]);
        assert!(synced_preferences_equal(&with(Some(true), true), &with(Some(true), true)));
    }

    #[test]
    fn unsaved_stays_the_rest_is_taken() {
        let (local, incoming) = (with(Some(true), false), with(Some(false), true));
        let done = merge_incoming_synced_preferences(MergeArgs { protected_fields: &["privacy"], ..args(&local, &incoming) });
        assert_eq!(done, Merged { merged: with(Some(true), true), wire: incoming, dirty_fields: vec![] });
    }

    #[test]
    fn just_saved_stays_and_counts_as_saved() {
        let (local, incoming) = (with(Some(true), false), with(None, true));
        let done = merge_incoming_synced_preferences(MergeArgs { recently_acked_fields: &["privacy"], ..args(&local, &incoming) });
        assert_eq!(done, Merged { merged: with(Some(true), true), wire: with(Some(true), true), dirty_fields: vec![] });
    }

    #[test]
    fn just_saved_with_a_merger_is_sent_again() {
        let mut local = with(None, false);
        let mut incoming = with(None, false);
        let kind = |on| Some(Rc::new(PrivacyPreferences { disable_stream_previews: on, show_active_now: Some(!on), ..Default::default() }));
        (local.privacy, incoming.privacy) = (kind(true), kind(false));
        let both = PrivacyPreferences { disable_stream_previews: true, show_active_now: Some(true), ..Default::default() };
        let expected = SyncedPreferences { privacy: Some(Rc::new(both)), ..Default::default() };
        let merge = |_: SyncedPreferencesField, _: &SyncedPreferences, _: &SyncedPreferences| Some(expected.clone());
        let done = merge_incoming_synced_preferences(MergeArgs {
            recently_acked_fields: &["privacy"],
            merge_settled: Some(&merge),
            ..args(&local, &incoming)
        });
        assert_eq!(done, Merged { merged: expected.clone(), wire: incoming.clone(), dirty_fields: vec!["privacy"] });
    }

    #[test]
    fn what_differs_from_the_one_on_its_way_is_sent_again() {
        let in_flight = SyncedPreferences {
            chat_input: Some(Rc::new(ChatInputSettings::default())),
            sudo_prompt: Some(Rc::new(SudoPromptState::default())),
            ..Default::default()
        };
        let incoming = SyncedPreferences { chat_input: in_flight.chat_input.clone(), ..Default::default() };
        let done = merge_incoming_synced_preferences(MergeArgs { in_flight: Some(&in_flight), sync_in_flight: true, ..args(&in_flight, &incoming) });
        assert_eq!((done.merged, done.dirty_fields), (incoming, vec!["sudoPrompt"]));
    }
}
