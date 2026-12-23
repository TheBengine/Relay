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

    pub fn keep_draft(&self, guild_id: Id, draft: Rc<SelfAssignableRoleDraft>) {
        self.drafts.borrow_mut().insert(guild_id, draft);
    }

    pub fn discard_draft(&self, guild_id: Id) {
        self.drafts.borrow_mut().remove(&guild_id);
    }

    pub fn request_open(&self, guild_id: Id) {
        self.open_requests.insert(guild_id);
    }

    pub fn take_open_request(&self, guild_id: Id) -> bool {
        self.open_requests.remove(&guild_id)
    }
}

rx::store!(pub fn self_assignable_role_editor() -> SelfAssignableRoleEditorStore = SelfAssignableRoleEditorStore::default(););
