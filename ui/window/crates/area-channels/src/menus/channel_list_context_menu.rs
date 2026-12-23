// SPDX-License-Identifier: AGPL-3.0-or-later
use std::rc::Rc;
use view::prelude::*;
#[component]
pub fn ChannelListContextMenu(guild: Rc<state::Guild>, on_close: Callback) -> Node { let _ = (guild, on_close); Node::Empty }
