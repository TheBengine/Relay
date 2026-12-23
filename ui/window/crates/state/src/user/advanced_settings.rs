// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/AdvancedSettings.ts

use host::storage::app;
use rx::Obs;

pub const UNREAD_BADGE_CUSTOMIZATION_STORAGE_KEY: &str = "AdvancedSettings:unreadBadgeCustomizationEnabled";
const KEEP_ATTACHMENTS_ON_EMPTY_MESSAGE_EDIT_STORAGE_KEY: &str = "AdvancedSettings:keepAttachmentsOnEmptyMessageEdit";
const EXPRESSION_CLONE_SHORTCUTS_STORAGE_KEY: &str = "AdvancedSettings:expressionCloneShortcutsEnabled";
const HIDE_BLOCKED_MESSAGES_STORAGE_KEY: &str = "AdvancedSettings:hideBlockedMessages";

#[derive(Default)]
pub struct AdvancedSettingsStore {
    unread_badge_customization_enabled: Obs<bool>,
    keep_attachments_on_empty_message_edit: Obs<bool>,
    expression_clone_shortcuts_enabled: Obs<bool>,
    hide_blocked_messages: Obs<bool>,
}

rx::store!(pub fn advanced_settings() -> AdvancedSettingsStore = AdvancedSettingsStore::default(););

pub fn parse_stored_boolean(raw: Option<&str>) -> bool {
    raw.is_some_and(|raw| raw.trim_matches([' ', '\t', '\n', '\r']) == "true")
}

fn change(field: &Obs<bool>, key: &str, value: bool) {
    if field.get_untracked() != value {
        field.set(value);
        app().set(key, value.to_string());
    }
}

impl AdvancedSettingsStore {
    pub fn unread_badge_customization_enabled(&self) -> bool {
        self.unread_badge_customization_enabled.get()
    }
    pub fn keep_attachments_on_empty_message_edit(&self) -> bool {
        self.keep_attachments_on_empty_message_edit.get()
    }
    pub fn expression_clone_shortcuts_enabled(&self) -> bool {
        self.expression_clone_shortcuts_enabled.get()
    }
    pub fn hide_blocked_messages(&self) -> bool {
        self.hide_blocked_messages.get()
    }
    pub fn set_unread_badge_customization_enabled(&self, value: bool) {
        change(&self.unread_badge_customization_enabled, UNREAD_BADGE_CUSTOMIZATION_STORAGE_KEY, value);
    }
    pub fn set_keep_attachments_on_empty_message_edit(&self, value: bool) {
        change(&self.keep_attachments_on_empty_message_edit, KEEP_ATTACHMENTS_ON_EMPTY_MESSAGE_EDIT_STORAGE_KEY, value);
    }
    pub fn set_expression_clone_shortcuts_enabled(&self, value: bool) {
        change(&self.expression_clone_shortcuts_enabled, EXPRESSION_CLONE_SHORTCUTS_STORAGE_KEY, value);
    }
    pub fn set_hide_blocked_messages(&self, value: bool) {
        change(&self.hide_blocked_messages, HIDE_BLOCKED_MESSAGES_STORAGE_KEY, value);
    }
}

pub fn start() {
    let settings = advanced_settings();
    let fields: [(&'static Obs<bool>, &str); 4] = [
        (&settings.unread_badge_customization_enabled, UNREAD_BADGE_CUSTOMIZATION_STORAGE_KEY),
        (&settings.keep_attachments_on_empty_message_edit, KEEP_ATTACHMENTS_ON_EMPTY_MESSAGE_EDIT_STORAGE_KEY),
        (&settings.expression_clone_shortcuts_enabled, EXPRESSION_CLONE_SHORTCUTS_STORAGE_KEY),
        (&settings.hide_blocked_messages, HIDE_BLOCKED_MESSAGES_STORAGE_KEY),
    ];
    let read = |(field, key): (&'static Obs<bool>, &str)| field.set(parse_stored_boolean(app().get(key).as_deref()));
    fields.into_iter().for_each(read);
    app()
        .on_change(move |change| {
            if change.external {
                fields.into_iter().filter(|(_, key)| change.key.as_deref().is_none_or(|changed| changed == *key)).for_each(read);
            }
        })
        .forever();
}
