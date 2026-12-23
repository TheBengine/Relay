// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/focus_ring/FocusRingScope.tsx and FocusRingManager.ts

use super::focus_ring_context::{FocusRingContextManager, FOCUS_RING_CONTEXT};
use css::FocusRing as styles;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;

rx::store!(fn rings() -> Obs<bool> = Obs::new(true););

/// `FocusRingManager.ringsEnabled`: follows `keyboard_mode()`.
pub fn rings_enabled() -> bool {
    rings().get()
}
pub fn set_rings_enabled(enabled: bool) {
    rings().set(enabled);
}

/// Draws the rings of the `FocusRing`s inside it, placed in `container_ref`:
/// `<FocusRingScope containerRef={scroller}>...</FocusRingScope>` stands inside that element.
#[component]
pub fn FocusRingScope(container_ref: ElementRef, children: Node) -> Node {
    let manager = use_memo((), FocusRingContextManager::new);
    use_effect(container_ref.clone(), with!((manager) move || manager.set_container(container_ref.get())));
    FOCUS_RING_CONTEXT.provide(manager, jsx! { <>{children}<Ring /></> })
}

#[component]
fn Ring() -> Node {
    let ring_context = use_context(&FOCUS_RING_CONTEXT);
    let draw_again = use_state(|| 0_u32);
    draw_again.get();
    let target = ring_context.target_element();
    use_effect(
        ring_context.clone(),
        with!((ring_context) move || {
            let draw = Callback::new(move |()| draw_again.update(|count| *count = count.wrapping_add(1)));
            ring_context.on_invalidate(Some(draw));
            move || ring_context.on_invalidate(None)
        }),
    );
    use_effect(
        (ring_context.clone(), target.clone()),
        with!((ring_context) move || {
            let target = target?;
            let frame = Rc::new(RefCell::new(None::<Frame>));
            let invalidate = with!((frame) move |_| {
                if frame.borrow().is_some() {
                    return;
                }
                let next = Frame::next(with!((frame, ring_context) move |_| {
                    frame.take();
                    ring_context.invalidate();
                }));
                frame.replace(Some(next));
            });
            let resized = ResizeWatch::new(&[&target], invalidate);
            Some(move || {
                frame.take();
                drop(resized);
            })
        }),
    );
    if !rings_enabled() || !ring_context.is_visible() {
        return Node::Empty;
    }
    jsx! {
        <div className={cx![styles::focusRing, ring_context.class_name()]} style={ring_context.style()}
            data-flx="ui.focus-ring.focus-ring-scope.ring.focus-ring" />
    }
}
