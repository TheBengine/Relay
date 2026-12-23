// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/events/*.ts

use crate::live::news::{tell, News};
use crate::*;
use base::constants::user_constants::relationship_types;
use base::wire::Relationship;
use std::rc::Rc;

pub(super) fn handle_relationship_change(data: &Rc<Relationship>, updated: bool) {
    relationships().update_relationship(data);
    member_search().handle_friendship_change(data.id, data.r#type.value() == Some(&relationship_types::FRIEND));
    //LATER read_states().handle_relationship_update();
    tell(News::PlacesChanged);
    tell(News::Relationship { relationship: data.clone(), updated });
}

pub(super) fn handle_relationship_remove(data: &Relationship) {
    relationships().remove_relationship(data.id);
    member_search().handle_friendship_change(data.id, false);
    //LATER read_states().handle_relationship_update();
    tell(News::PlacesChanged);
}
