// SPDX-License-Identifier: AGPL-3.0-or-later
use std::rc::Rc;
use view::prelude::*;
#[component]
pub fn CategoryContextMenu(category: Rc<state::Channel>, on_close: Callback) -> Node { let _ = (category, on_close); Node::Empty }
