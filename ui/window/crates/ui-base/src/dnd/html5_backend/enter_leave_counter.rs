// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-html5-backend 16: EnterLeaveCounter.ts

use view::prelude::*;
use view::web::{EventTarget, Node};

/// Every element tells when the pointer enters or leaves it. Counted together
/// they say when it enters and leaves the page.
#[derive(Default)]
pub(super) struct EnterLeaveCounter {
    entered: Vec<EventTarget>,
}

pub(super) fn is_node_in_document(node: Option<&Node>) -> bool {
    node.is_some() && dom::document().body().is_some_and(|body| body.contains(node))
}

impl EnterLeaveCounter {
    /// Whether this is the first one entered.
    pub fn enter(&mut self, entering: Option<EventTarget>) -> bool {
        let previous = self.entered.len();
        let node = entering.as_ref().and_then(|entering| entering.dyn_ref::<Node>());
        self.entered.retain(|entered| {
            let entered = entered.dyn_ref::<Node>();
            is_node_in_document(entered) && entered.is_some_and(|entered| entered.contains(node))
        });
        if let Some(entering) = entering {
            if !self.entered.contains(&entering) {
                self.entered.push(entering);
            }
        }
        previous == 0 && !self.entered.is_empty()
    }

    /// Whether this was the last one.
    pub fn leave(&mut self, leaving: Option<EventTarget>) -> bool {
        let previous = self.entered.len();
        self.entered
            .retain(|entered| is_node_in_document(entered.dyn_ref::<Node>()) && Some(entered) != leaving.as_ref());
        previous > 0 && self.entered.is_empty()
    }

    pub fn reset(&mut self) {
        self.entered.clear();
    }
}
