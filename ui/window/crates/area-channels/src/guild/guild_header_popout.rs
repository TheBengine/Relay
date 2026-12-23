// SPDX-License-Identifier: AGPL-3.0-or-later
use std::rc::Rc;
use view::prelude::*;
#[component]
pub fn GuildHeaderPopout(guild: Rc<state::Guild>) -> Node { let _ = (guild); Node::Empty }
