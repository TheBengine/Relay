// SPDX-License-Identifier: AGPL-3.0-or-later
// From @tanstack/react-virtual 3.19: `useVirtualizer`

use super::tanstack_virtual_core::{Core, VirtualItem, VirtualizerOptions};
use std::rc::Rc;
use view::prelude::*;

/// Which rows of a long list to make, and where. As with `useVirtualizer`:
/// ```ignore
/// let rows = use_virtualizer(VirtualizerOptions {
///     count, overscan: 3, scroll_margin: 0.0,
///     get_scroll_element: Callback::new(move |()| scroller.viewport()),
///     estimate_size: Callback::new(|_| 220.0),
/// });
/// jsx! { <div style={style! { "height" => px(rows.total_size()) }}>
///     {rows.items().iter().map(|row| jsx! {
///         <div key={row.index} ref={rows.measure_element()} data-index={row.index}
///             style={style! { "transform" => format!("translateY({}px)", row.start) }}>...</div>
///     }).collect::<Vec<_>>()}
/// </div> }
/// ```
#[derive(Clone)]
pub struct Virtualizer {
    core: Rc<Core>,
    measure: Callback<Option<web::Element>>,
}

impl Virtualizer {
    /// `getVirtualItems()`
    pub fn items(&self) -> Vec<VirtualItem> {
        self.core.items()
    }
    /// `getTotalSize()`: the height of all rows.
    pub fn total_size(&self) -> f64 {
        self.core.total_size()
    }
    /// The `ref` of each row, which also has its number in `data-index`.
    pub fn measure_element(&self) -> Callback<Option<web::Element>> {
        self.measure.clone()
    }
}

pub fn use_virtualizer(options: VirtualizerOptions) -> Virtualizer {
    let changes = use_state(|| 0u32);
    changes.get();
    let virtualizer = use_memo((), with!((options) move || {
        let core = Core::new(options, move || changes.update(|changes| *changes = changes.wrapping_add(1)));
        let measure = Callback::new(with!((core) move |row| core.measure_element(row)));
        Virtualizer { core, measure }
    }));
    let core = virtualizer.core.clone();
    core.options.replace(options);
    use_layout_effect((), with!((core) move || move || core.cleanup()));
    use_layout_effect(Always, move || core.will_update());
    virtualizer
}
