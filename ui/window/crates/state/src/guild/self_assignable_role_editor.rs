// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/SelfAssignableRoleEditor.ts

use crate::guild::guild::SelfAssignableRole;
use base::{Id, Str};
use rx::ObsSet;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct SelfAssignableRoleDraftSection {
    pub key: Str,
    pub id: Option<Str>,
    pub content: Str,
    pub roles: Vec<SelfAssignableRole>,
    pub max_roles: Option<u32>,
    pub required_role_ids: Vec<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SelfAssignableRoleDraft {
    pub initial: Vec<SelfAssignableRoleDraftSection>,
    pub sections: Vec<SelfAssignableRoleDraftSection>,
    pub next_key: u32,
}

#[derive(Default)]
pub struct SelfAssignableRoleEditorStore {
    drafts: RefCell<HashMap<Id, Rc<SelfAssignableRoleDraft>>>,
    pub open_requests: ObsSet<Id>,
}

impl SelfAssignableRoleEditorStore {
    pub fn get_draft(&self, guild_id: Id) -> Option<Rc<SelfAssignableRoleDraft>> {
        self.drafts.borrow().get(&guild_id).cloned()
    }
}

rx::store!(pub fn self_assignable_role_editor() -> SelfAssignableRoleEditorStore = SelfAssignableRoleEditorStore::default(););
