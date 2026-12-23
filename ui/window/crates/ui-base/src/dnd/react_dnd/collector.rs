// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd 16: hooks/{useCollector,useMonitorOutput,useCollectedProps}.ts

use std::rc::Rc;
use view::prelude::*;

type Collect<C> = Rc<dyn Fn() -> C>;

/// What `collect` answered for this render, and a function that asks again
/// and renders the component when the answer is another one.
pub(super) fn use_collector<C: Clone + PartialEq + 'static>(
    collect: Collect<C>,
    on_update: Option<Rc<dyn Fn()>>,
) -> (C, Rc<dyn Fn()>) {
    let state = use_state(|| collect());
    let collected = state.get();
    let update: Rc<dyn Fn()> = Rc::new({
        let collected = collected.clone();
        // Compared with what this render shows, not with what waits to be shown.
        move || {
            let next = collect();
            if collected != next {
                state.set(next);
                if let Some(on_update) = &on_update {
                    on_update();
                }
            }
        }
    });
    use_layout_effect(Always, with!((update) move || update()));
    (collected, update)
}
