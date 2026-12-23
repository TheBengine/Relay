// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/keybinds_tab/{AssignableActionOptions,shared}.ts

use base::{tr, Str};
use shared::keybind_sections::chips_for_default_entry;
use state::input::input_keybind::{input_keybind, platform, KeybindConfig};
use state::input::keybind_commands::KeybindCommand::{self, *};
use state::input::keybind_utils::format_key_combo;
use ui::combobox::ComboboxOption;
use ui::keybind_hint::KeyCombo;

pub const UNASSIGNED: &str = "__unassigned__";

const FEATURED: [KeybindCommand; 11] = [
    VoicePushToTalk,
    VoicePushToTalkPriority,
    VoicePushToMute,
    VoicePriorityVad,
    VoiceToggleMute,
    VoiceToggleDeafen,
    VoiceToggleVad,
    VoiceToggleCamera,
    VoiceSwitchChannel,
    NavHistoryBack,
    NavHistoryForward,
];

/// Shortcuts that share a row when they follow each other.
const PAIRS: [(KeybindCommand, KeybindCommand); 11] = [
    (MessageReplyPrev, MessageReplyNext),
    (MessageEditPrev, MessageEditNext),
    (NavSectionPrev, NavSectionNext),
    (NavGuildPrev, NavGuildNext),
    (NavChannelPrev, NavChannelNext),
    (NavHistoryBack, NavHistoryForward),
    (NavUnreadPrev, NavUnreadNext),
    (NavMentionPrev, NavMentionNext),
    (ChatScrollUp, ChatScrollDown),
    (DndMoveUp, DndMoveDown),
    (SystemSwitchAccountPrev, SystemSwitchAccountNext),
];

/// `getCustomKeybindActionLabel`: says of the two halves of a shared row which is which. `label`: what it is called otherwise.
pub fn action_label(action: KeybindCommand, label: Option<&Str>) -> Str {
    match action {
        NavGuildPrev => tr!("Switch to previous community"),
        NavGuildNext => tr!("Switch to next community"),
        NavChannelPrev => tr!("Switch to previous channel"),
        NavChannelNext => tr!("Switch to next channel"),
        NavHistoryBack => tr!("Move back through page history"),
        NavHistoryForward => tr!("Move forward through page history"),
        NavUnreadPrev => tr!("Jump to previous unread channel"),
        NavUnreadNext => tr!("Jump to next unread channel"),
        NavMentionPrev => tr!("Jump to previous unread channel with mentions"),
        NavMentionNext => tr!("Jump to next unread channel with mentions"),
        DndMoveUp => tr!("Move item up"),
        DndMoveDown => tr!("Move item down"),
        MessageReplyPrev => tr!("Reply to message above"),
        MessageReplyNext => tr!("Reply to message below"),
        MessageEditPrev => tr!("Edit your message above"),
        MessageEditNext => tr!("Edit your message below"),
        _ => label.cloned().unwrap_or_else(|| action.as_str().into()),
    }
}

/// What a person's own shortcut is called: also one whose action this version does not know.
pub fn entry_label(action: Option<&Str>) -> Option<Str> {
    let action = action?;
    let Some(command) = KeybindCommand::parse(action) else { return Some(action.clone()) };
    let default = input_keybind().get_default_by_action(command);
    Some(action_label(command, default.as_ref().map(|default| &default.label)))
}

pub fn assignable_action_options(current: Option<KeybindCommand>) -> Vec<ComboboxOption> {
    let defaults = input_keybind().get_defaults();
    let usual = defaults.iter().filter(|entry| !entry.informational_only).map(|entry| entry.action);
    let mut included = Vec::new();
    for action in FEATURED.into_iter().chain(usual).chain(current) {
        if !included.contains(&action) {
            included.push(action);
        }
    }
    let label = |action: &KeybindCommand| {
        action_label(*action, defaults.iter().find(|entry| entry.action == *action).map(|entry| &entry.label))
    };
    let options = included.iter().map(|action| ComboboxOption::new(action.as_str(), label(action)));
    std::iter::once(ComboboxOption::new(UNASSIGNED, tr!("Unassigned"))).chain(options).collect()
}

/// One shortcut a row, or two.
pub fn partition_merged_rows(entries: Vec<KeybindConfig>) -> Vec<Vec<KeybindConfig>> {
    let mut rows: Vec<Vec<KeybindConfig>> = Vec::new();
    for entry in entries {
        match rows.last_mut() {
            Some(row) if row.len() == 1 && PAIRS.contains(&(row[0].action, entry.action)) => row.push(entry),
            _ => rows.push(vec![entry]),
        }
    }
    rows
}

pub fn normalize_query(query: &str) -> String {
    query.trim().to_lowercase()
}
pub fn entry_matches_query(entry: &KeybindConfig, normalized: &str) -> bool {
    let has = |text: &Str| text.to_lowercase().contains(normalized);
    normalized.is_empty() || has(&entry.label) || chips_for_default_entry(entry, platform().mac).iter().any(has)
}
pub fn combo_matches_query(combo: &KeyCombo, normalized: &str) -> bool {
    let formatted = format_key_combo(combo, platform().mac).to_lowercase();
    normalized.is_empty() || formatted.contains(normalized) || combo.key.to_lowercase().contains(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;
    use state::input::input_keybind::KeybindSection;

    #[test]
    fn neighbours_that_belong_together_share_a_row() {
        let entry = |action| KeybindConfig::new(action, "x".into(), KeybindSection::Navigation, KeyCombo::default());
        let rows = partition_merged_rows([NavGuildPrev, NavGuildNext, NavChannelNext, NavUnreadPrev, NavUnreadNext].map(entry).to_vec());
        assert_eq!(rows.iter().map(Vec::len).collect::<Vec<_>>(), [2, 1, 2]);
    }
}
