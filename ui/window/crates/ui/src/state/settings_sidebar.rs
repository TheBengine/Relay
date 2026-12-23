// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/SettingsSidebar.ts

use rx::Obs;
use view::prelude::*;

/// `SettingsSidebar`: a page can put its own list in place of the menu.
#[derive(Default)]
pub struct SettingsSidebar {
    owner_id: Obs<Option<Str>>,
    override_content: Obs<Node>,
    use_override: Obs<bool>,
    dismissed_owner_id: Obs<Option<Str>>,
}

rx::store!(pub fn settings_sidebar() -> SettingsSidebar = SettingsSidebar::default(););

impl SettingsSidebar {
    pub fn override_content(&self) -> Node {
        self.override_content.get()
    }
    pub fn use_override(&self) -> bool {
        self.use_override.get()
    }
    pub fn has_override(&self) -> bool {
        self.override_content.with(|content| !content.is_empty())
    }
    fn is_of_another(&self, owner: Option<&str>) -> bool {
        self.owner_id.with(|id| matches!((id.as_deref(), owner), (Some(id), Some(owner)) if id != owner))
    }
    /// Whether the list that is there came from `owner`.
    pub fn belongs_to(&self, owner: &str) -> bool {
        self.owner_id.with(|id| id.as_deref() == Some(owner))
    }
    pub fn set_override(&self, owner: &str, content: Node, default_on: bool) {
        self.owner_id.set(Some(owner.to_string().into()));
        self.override_content.set(content);
        self.dismissed_owner_id.set(None);
        self.use_override.set(default_on);
    }
    pub fn update_override(&self, owner: &str, content: Node) {
        if !self.is_of_another(Some(owner)) {
            self.override_content.set(content);
        }
    }
    pub fn clear_override(&self, owner: Option<&str>) {
        if self.is_of_another(owner) {
            return;
        }
        self.owner_id.set(None);
        self.override_content.set(Node::Empty);
        self.dismissed_owner_id.set(None);
        self.use_override.set(false);
    }
    pub fn dismiss_override(&self, owner: Option<&str>) {
        if self.is_of_another(owner) {
            return;
        }
        let target = owner.map(|owner| Str::from(owner.to_string())).or_else(|| self.owner_id.get());
        self.use_override.set(false);
        self.dismissed_owner_id.set(target);
    }
    pub fn set_use_override(&self, value: bool) {
        if !self.has_override() {
            self.use_override.set(false);
            return;
        }
        if value {
            self.dismissed_owner_id.set(None);
        }
        self.use_override.set(value);
    }
    pub fn activate_override(&self, owner: Option<&str>) {
        if self.has_override() && !self.is_of_another(owner) {
            self.use_override.set(true);
            self.dismissed_owner_id.set(None);
        }
    }
    pub fn is_dismissed(&self, owner: Option<&str>) -> bool {
        let dismissed = self.dismissed_owner_id.get();
        dismissed.is_some() && owner.map(|owner| Str::from(owner.to_string())).or_else(|| self.owner_id.get()) == dismissed
    }
}
