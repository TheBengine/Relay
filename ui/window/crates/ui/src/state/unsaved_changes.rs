// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/UnsavedChanges.ts, ui/commands/UnsavedChangesCommands.ts and
// user/hooks/useUnsavedChangesFlash.ts

use crate::ButtonVariant;
use rx::ObsMap;
use view::prelude::*;

/// What the bar with "You have unsaved changes." says and does for a tab.
#[derive(Clone, Default, PartialEq)]
pub struct TabData {
    pub on_reset: Option<Callback>,
    pub on_save: Option<Callback>,
    pub is_submitting: bool,
    pub banner_text: Option<Str>,
    pub reset_label: Option<Str>,
    pub save_label: Option<Str>,
    pub save_variant: Option<ButtonVariant>,
}

/// By tab, such as `"my_profile"`.
#[derive(Default)]
pub struct UnsavedChanges {
    unsaved_changes: ObsMap<Str, bool>,
    flash_triggers: ObsMap<Str, u32>,
    tab_data: ObsMap<Str, TabData>,
}

rx::store!(pub fn unsaved_changes() -> UnsavedChanges = UnsavedChanges::default(););

fn key(tab: &str) -> Str {
    tab.to_string().into()
}

impl UnsavedChanges {
    pub fn has(&self, tab: &str) -> bool {
        self.unsaved_changes.get(&key(tab)).unwrap_or(false)
    }
    pub fn flash_trigger(&self, tab: &str) -> u32 {
        self.flash_triggers.get(&key(tab)).unwrap_or(0)
    }
    pub fn tab_data(&self, tab: &str) -> TabData {
        self.tab_data.get(&key(tab)).unwrap_or_default()
    }
    pub fn set_unsaved_changes(&self, tab: &str, has_changes: bool) {
        self.unsaved_changes.insert(key(tab), has_changes);
    }
    /// The bar turns red for a moment: this tab is not left before its changes are saved or reset.
    pub fn trigger_flash_effect(&self, tab: &str) {
        let count = rx::untracked(|| self.flash_trigger(tab));
        self.flash_triggers.insert(key(tab), count + 1);
    }
    pub fn clear_unsaved_changes(&self, tab: &str) {
        self.unsaved_changes.remove(&key(tab));
        self.tab_data.remove(&key(tab));
    }
    pub fn set_tab_data(&self, tab: &str, data: TabData) {
        self.tab_data.insert(key(tab), data);
    }
    /// `true`, and the bar flashes, when the tab has changes that are not saved.
    pub fn check(&self, tab: &str) -> bool {
        let unsaved = rx::untracked(|| self.has(tab));
        if unsaved {
            self.trigger_flash_effect(tab);
        }
        unsaved
    }
}

pub struct UnsavedChangesFlash {
    pub show_unsaved_banner: bool,
    pub flash_banner: bool,
    pub tab_data: TabData,
}

/// For the window that shows this tab. Before it leaves: `unsaved_changes().check(tab)`.
pub fn use_unsaved_changes_flash(tab: Option<&str>) -> UnsavedChangesFlash {
    let tab = tab.unwrap_or_default();
    let flash_banner = use_state(|| false);
    let last_flash_trigger = use_state(|| 0u32);
    let flash_trigger = unsaved_changes().flash_trigger(tab);
    use_effect((flash_trigger, last_flash_trigger.get()), move || {
        if flash_trigger > last_flash_trigger.get() {
            flash_banner.set(true);
            last_flash_trigger.set(flash_trigger);
            view::set_timeout(300, move || flash_banner.set(false));
        }
    });
    UnsavedChangesFlash {
        show_unsaved_banner: unsaved_changes().has(tab),
        flash_banner: flash_banner.get(),
        tab_data: unsaved_changes().tab_data(tab),
    }
}
