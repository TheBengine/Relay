// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/state/Relationships.ts

use crate::initialization;
use crate::relationship::relationship::Relationship;
use base::constants::user_constants::relationship_types;
use base::wire;
use base::Id;
use rx::ObsMap;
use std::rc::Rc;

#[derive(Default)]
pub struct RelationshipsStore {
    relationships: ObsMap<Id, Rc<Relationship>>,
}

impl RelationshipsStore {
    pub fn load_relationships(&self, relationships: &[wire::Relationship]) {
        rx::batch(|| {
            if !rx::untracked(|| initialization().is_stale()) {
                self.relationships.clear();
            }
            for id in rx::untracked(|| self.relationships.keys()) {
                if !relationships.iter().any(|relationship| relationship.id == id) {
                    self.relationships.remove(&id);
                }
            }
            for relationship in relationships {
                self.relationships.insert(relationship.id, Rc::new(Relationship::new(relationship)));
            }
        });
    }

    pub fn hydrate_from_snapshot(&self, relationships: &[wire::Relationship]) {
        self.load_relationships(relationships);
    }

    pub fn update_relationship(&self, relationship: &wire::Relationship) {
        rx::batch(|| {
            let next = match rx::untracked(|| self.relationships.get(&relationship.id)) {
                Some(existing) => existing.with_updates(relationship),
                None => Relationship::new(relationship),
            };
            self.relationships.insert(relationship.id, Rc::new(next));
        });
    }

    pub fn remove_relationship(&self, relationship_id: Id) {
        self.relationships.remove(&relationship_id);
    }

    pub fn get_relationship(&self, relationship_id: Id) -> Option<Rc<Relationship>> {
        self.relationships.get(&relationship_id)
    }

    /// Relay's private calls are between friends (`relayCanCall` in PrivateCallMenuUtils.ts).
    pub fn can_call(&self, user_id: Id) -> bool {
        self.get_relationship(user_id).is_some_and(|relationship| relationship.kind == relationship_types::FRIEND)
    }
    pub fn relationship_list(&self) -> Vec<Rc<Relationship>> {
        self.relationships.values()
    }

    pub fn blocked_user_ids(&self) -> Vec<Id> {
        self.relationships.with_all(|all| {
            all.values().filter(|relationship| relationship.kind == relationship_types::BLOCKED).map(|relationship| relationship.id).collect()
        })
    }

    pub fn get_relationships(&self) -> Vec<Rc<Relationship>> {
        self.relationship_list()
    }

    pub fn is_blocked(&self, user_id: Id) -> bool {
        self.relationships.with(&user_id, |known| known.is_some_and(|relationship| relationship.kind == relationship_types::BLOCKED))
    }
}

rx::store!(pub fn relationships() -> RelationshipsStore = RelationshipsStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(text: &str) -> wire::Relationship {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn updates_keep_what_they_do_not_name() {
        let all = relationships();
        all.load_relationships(&[
            wire(r#"{"id":"7","type":1,"user":{"id":"7","username":"g"},"since":"2026-12-23T00:00:00Z","nickname":"n","share_voice_activity":false}"#),
            wire(r#"{"id":"8","type":2}"#),
        ]);
        assert_eq!((all.blocked_user_ids(), all.is_blocked(Id(8)), all.is_blocked(Id(9))), (vec![Id(8)], true, false));
        all.update_relationship(&wire(r#"{"id":"7","user":{"id":"7","global_name":"G"}}"#));
        let friend = all.get_relationship(Id(7)).unwrap();
        assert_eq!((friend.kind, friend.nickname.as_deref(), friend.share_voice_activity), (1, Some("n"), false));
        assert_eq!(friend.user().unwrap().display_name(), "G");
        all.update_relationship(&wire(r#"{"id":"7","type":2,"nickname":null}"#));
        assert_eq!((all.get_relationship(Id(7)).unwrap().nickname.clone(), all.blocked_user_ids()), (None, vec![Id(7), Id(8)]));
        all.load_relationships(&[]);
        assert!(all.get_relationships().is_empty());
    }
}
