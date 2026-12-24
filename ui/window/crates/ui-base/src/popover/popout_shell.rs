// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/PopoverPopouts.tsx: PopoutItem

use super::popover_utils::*;
use super::*;
use crate::accessibility::accessibility;
use crate::floating::elements::{listed, Reference, VirtualElement};
use crate::floating::{use_floating, FloatingFocusManager, FloatingOptions, InitialFocus};
use crate::hooks::{use_anti_shift_floating, AntiShiftOptions};
use crate::motion::{self, Initial, Target, Transition};
use crate::overlay::dismiss_guard::was_pointer_down_inside;
use crate::state::{keyboard_mode, layer_manager, popouts, LayerType};
use crate::target;
use crate::utils::document_placement::to_document_placement;
use crate::utils::later;
use crate::utils::window_focus_interaction_guard::can_use;
use css::PopoverPopout as styles;
use std::cell::RefCell;
use std::rc::Rc;
use view::web::Element;
use view::MutationWatch;

const FOCUSABLE: &str = "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), \
    [tabindex]:not([tabindex=\"-1\"]), [role=\"menuitem\"], [role=\"menuitemcheckbox\"], [role=\"menuitemradio\"], \
    [contenteditable=\"\"], [contenteditable=\"true\"]";

/// Its definition; two are the same only when nothing was opened anew.
#[derive(Clone)]
pub(super) struct Shown(Rc<PopoutDefinition>);
impl PartialEq for Shown {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl From<Rc<PopoutDefinition>> for Shown {
    fn from(popout: Rc<PopoutDefinition>) -> Self {
        Self(popout)
    }
}

fn initial_focus_target(root: &HtmlElement) -> Option<Element> {
    root.query_selector("[data-autofocus], [autofocus]").ok().flatten().or_else(|| {
        listed(root.query_selector_all(FOCUSABLE)).into_iter().find(|element| {
            element.get_attribute("aria-hidden").as_deref() != Some("true") && !element.has_attribute("data-resizable-pane-edge")
        })
    })
}

/// Tells once when `target` is taken off the page.
fn observe_removal(target: &HtmlElement, removed: impl Fn() + 'static) -> Option<impl FnOnce() + 'static> {
    let frame = Rc::new(RefCell::new(None::<Frame>));
    let options = web::MutationObserverInit::new();
    options.set_child_list(true);
    let (target, removed) = (target.clone(), Rc::new(removed));
    let mut parent = Some(target.parent_element()?);
    let first = parent.clone()?;
    let watch = MutationWatch::new(&first, &options, with!((target, frame) move |_| {
        if frame.borrow().is_some() {
            return;
        }
        let (target, removed, kept) = (target.clone(), removed.clone(), Rc::downgrade(&frame));
        *frame.borrow_mut() = Some(Frame::next(move |_| {
            if let Some(frame) = kept.upgrade() {
                later(frame.take());
            }
            if !target.is_connected() {
                removed();
            }
        }));
    }));
    while let Some(next) = parent.and_then(|parent| parent.parent_element()) {
        let _ = watch.observer().observe_with_options(&next, &options);
        parent = Some(next);
    }
    Some(move || later((watch, frame.take())))
}

struct Movement {
    initial: Initial,
    animate: Target,
    transition: Transition,
}

fn movement(kind: PopoutAnimation, moves: bool, is_open: bool, is_rtl: bool) -> Movement {
    let opacity = if is_open { 1 } else { 0 };
    if !moves || kind == PopoutAnimation::None {
        return Movement {
            initial: Initial::AtRest,
            animate: target! { "opacity" => opacity, "x" => 0, "scale" => 1 },
            transition: Transition::none(),
        };
    }
    if kind.is_profile_slide() {
        let from = if (kind == PopoutAnimation::ProfileSlideInverted) != is_rtl { -10 } else { 10 };
        return Movement {
            initial: target! { "opacity" => 0, "x" => from }.into(),
            animate: target! { "opacity" => opacity, "x" => if is_open { 0 } else { from } },
            transition: Transition::tween(0.14).ease(motion::Ease::EaseOut),
        };
    }
    Movement {
        initial: target! { "opacity" => 0, "scale" => 0.98 }.into(),
        animate: target! { "opacity" => opacity, "scale" => if is_open { 1.0 } else { 0.98 }, "x" => 0 },
        transition: Transition::tween(0.25).ease(motion::Ease::EaseInOut),
    }
}

/// A click on one of these is none outside, wherever it is.
fn is_never_outside(element: &Element) -> bool {
    let is_in = |selector: &str| element.closest(selector).ok().flatten().is_some();
    is_in("[role=\"dialog\"][aria-modal=\"true\"]")
        || element.get_attribute("class").unwrap_or_default().contains("backdrop")
        || is_in(".focusLock")
        || is_in("[data-native-titlebar]")
}

#[component]
pub(super) fn PopoutItem(popout: Rc<PopoutDefinition>, is_topmost: bool, is_closing_requested: bool) -> Node {
    let key = popout.key.clone();
    let target = popout.target.clone();
    let document = target.owner_document().unwrap_or_else(dom::document);
    let shown = Shown::from(popout.clone());
    let label = use_memo(target.clone(), || {
        let own = target.get_attribute("aria-label").filter(|label| !label.is_empty());
        let text = || target.text_content().map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "));
        own.or_else(text).filter(|label| !label.is_empty()).map(Str::from)
    });
    let reference = use_memo((popout.frozen_target_rect, target.clone()), || match popout.frozen_target_rect {
        Some(rect) => Reference::from(VirtualElement::new(Some(&target), move || rect)),
        None => Reference::from(&target),
    });
    let is_frozen = popout.frozen_target_rect.is_some();
    let floating = use_anti_shift_floating(Some(reference), AntiShiftOptions {
        placement: to_document_placement(popout.position, Some(&target)),
        offset_main_axis: popout.offset_main_axis,
        offset_cross_axis: popout.offset_cross_axis,
        ignore_titlebar_boundary: popout.ignore_titlebar_boundary,
        should_auto_update: !is_frozen && popout.should_auto_update,
        should_observe_floating_resize: !is_frozen || !popout.constrain_height,
        constrain_height: popout.constrain_height,
    });
    let state = floating.state;
    let resizing = PopoutResizePositionController {
        begin: floating.begin_manual_positioning.clone(),
        placement: Some(state.placement),
    };
    let focus = use_floating(FloatingOptions { open: Some(true), ..FloatingOptions::default() });
    let set_reference = focus.set_reference.clone();
    use_layout_effect(target.clone(), with!((target) move || set_reference.call(Some(target.into()))));
    let (set_floating, set_focus) = (floating.set_floating.clone(), focus.set_floating.clone());
    let set_node = use_callback((), move |node: Option<Element>| {
        set_floating.call(node.clone());
        set_focus.call(node);
    });

    let reduced = accessibility().use_reduced_motion();
    let is_keyboard_mode = keyboard_mode().enabled();
    let is_visible = use_state(|| true);
    let is_target_there = use_state(|| target.is_connected());
    let has_focused = use_ref(|| false);
    let keyboard_dismiss = use_ref(|| None::<HtmlElement>);
    let close_timer = use_ref(|| None::<Timer>);
    let node = floating.node;
    let (animation, stays) = (popout.animation_type, popout.keep_open_on_target_unmount);
    let begin_close = use_callback((animation, reduced, key.clone()), with!((key) move |()| {
        if close_timer.with(Option::is_some) {
            return;
        }
        is_visible.set(false);
        let ms = match animation {
            PopoutAnimation::None => 0,
            _ if reduced => 0,
            kind if kind.is_profile_slide() => 140,
            _ => 250,
        };
        let key = key.clone();
        close_timer.set(Some(Timer::after(ms, move || {
            later(close_timer.take());
            popouts().finish_close(&key);
        })));
    }));
    use_layout_effect((target.clone(), stays, begin_close.clone()), with!((target, begin_close) move || {
        let is_there = target.is_connected();
        is_target_there.set(is_there);
        if !is_there && !stays {
            begin_close.run();
        }
    }));
    let was_requested = use_ref(|| is_closing_requested);
    use_effect((is_closing_requested, begin_close.clone()), with!((begin_close) move || {
        let was_requested = was_requested.replace(is_closing_requested);
        if is_closing_requested {
            begin_close.run();
        } else if was_requested {
            later(close_timer.take());
            is_visible.set(true);
        }
    }));
    use_effect((), move || move || later(close_timer.take()));

    let is_usable = stays || is_target_there.get();
    use_layout_effect((state.is_ready, is_visible.get(), is_usable), move || {
        if !state.is_ready || !untracked(|| is_visible.get()) || !is_usable || has_focused.get() {
            return None;
        }
        // Chosen now, so that a list still being fetched does not take the focus; given after the frame that placed it,
        // because the focus manager gives the focus back once in that same frame.
        let chosen = node.get().and_then(|root| initial_focus_target(&root));
        Some(Timer::after(0, move || {
            let Some(root) = node.get() else { return };
            let to = chosen.filter(|element| element.is_connected()).unwrap_or_else(|| {
                if !root.has_attribute("tabindex") {
                    root.set_tab_index(-1);
                }
                root.clone().into()
            });
            focus_without_scrolling(&to);
            has_focused.set(true);
        }))
    });

    let resolve = with!((key, target, popout) move || {
        let to = popout.return_focus_ref.as_ref().and_then(ElementRef::get).map(JsCast::unchecked_into);
        layer_manager().is_top_layer(LayerType::Popout, &key).then(|| to.unwrap_or_else(|| target.clone()))
    });
    use_effect((shown.clone(), target.clone()), with!((document) move || {
        document.default_view().map(|window| observe_keyboard_dismiss(&window, keyboard_dismiss, resolve))
    }));
    use_effect((shown, begin_close.clone()), with!((target, begin_close, popout, key, document) move || {
        let lost = with!((target, begin_close) move || {
            if !target.is_connected() {
                is_target_there.set(false);
                if !stays {
                    begin_close.run();
                }
            }
        });
        if !target.is_connected() {
            lost();
            if !stays {
                return Cleanup::NONE;
            }
        }
        let element = node.get();
        let on_click = with!((target) move |event: web::MouseEvent| {
            let inside = element.as_ref().map(|element| element.as_ref());
            if layer_manager().has_type(LayerType::ContextMenu) || was_pointer_down_inside(inside) {
                return;
            }
            let clicked = event.target().map(|target| target.unchecked_into::<web::Node>());
            let Some(clicked) = clicked.filter(|clicked| clicked.node_type() == web::Node::ELEMENT_NODE) else { return };
            let clicked = clicked.unchecked_into::<Element>();
            let is_outside = inside.is_some_and(|inside| !inside.contains(Some(&clicked)));
            if target.contains(Some(&clicked)) || is_never_outside(&clicked) || !is_outside {
                return;
            }
            let other = clicked.closest("[data-popout-key]").ok().flatten().and_then(|other| other.get_attribute("data-popout-key"));
            if other.is_some_and(|other| popouts().is_dependent_on(&other.into(), &key)) {
                return;
            }
            if popout.on_close_request.as_ref().is_none_or(|may_close| may_close.call(Some(event.into()))) {
                begin_close.run();
            }
        });
        let clicks = Listener::with(&document, "click", Listen::CAPTURE, on_click);
        let watching = target.is_connected().then(|| observe_removal(&target, lost)).flatten();
        Cleanup::new(move || {
            if let Some(stop) = watching {
                stop();
            }
            later(clicks);
        })
    }));

    let is_positioned = animation == PopoutAnimation::None || state.is_ready;
    let is_open = is_visible.get() && !is_closing_requested;
    let is_rtl = document.document_element().and_then(|root| root.get_attribute("dir")).as_deref() == Some("rtl");
    let Movement { initial, animate, transition } = movement(animation, !reduced, is_open && is_usable && is_positioned, is_rtl);
    let hovered = |run: &Option<Callback>| run.clone().filter(|_| popout.hover_mode);
    let guarded = |e: AnyEvent| {
        let root = e.current_target().owner_document().and_then(|document| document.document_element());
        if !root.is_some_and(|root| can_use(&root)) {
            e.stop_propagation();
        }
    };
    let on_key_down = |e: KeyboardEvent| {
        let shell = e.current_target();
        let is_arrow = matches!(e.key().as_str(), "ArrowDown" | "ArrowUp");
        if e.target_element().as_ref() == Some(&shell) && is_arrow && focus_menu_item(&shell, e.key() == "ArrowUp") {
            e.prevent_default();
            e.stop_propagation();
        }
    };
    let inside = use_callback(target.clone(), {
        let (target, to) = (target.clone(), popout.return_focus_ref.clone());
        move |()| inside_elements(&target, to.as_ref().and_then(ElementRef::get))
    });
    let returns = resolve_return_focus(
        popout.return_focus_on_close,
        is_keyboard_mode,
        popout.return_focus_ref.clone(),
        keyboard_dismiss,
        is_target_there.get(),
    );
    let style = floating.style().merge(style! {
        "z-index" => popout.z_index_boost.map(|boost| 1000 + boost),
        "pointer-events" => if is_positioned && is_usable && is_open { "auto" } else { "none" },
        "display" => (!is_usable).then_some("none"),
        "visibility" => if state.is_ready && is_usable { "visible" } else { "hidden" },
    });
    let given = PopoutRender { popout_key: key.clone(), on_close: begin_close };
    let captures = Attrs::new()
        .on_capture("mousemove", guarded)
        .on_capture("mouseover", guarded)
        .on_capture("pointermove", guarded)
        .on_capture("pointerover", guarded);
    let content = jsx! {
        <motion::Div id={&key} ref={set_node} role="group" className={cx![styles::popout, popout.container_class.clone()]} tabIndex={-1}
            data-popout-key={&key} onMouseEnter={hovered(&popout.on_content_mouse_enter)}
            onMouseLeave={hovered(&popout.on_content_mouse_leave)} onKeyDown={on_key_down} {..captures} style={style}
            initial={initial} animate={animate} transition={transition} data-flx="ui.popover.popouts.popout-item.popout">
            {popout.render.call(given)}
        </motion::Div>
    };
    jsx! {
        <div role="dialog" aria-label={label} data-flx="ui.popover.popouts.popout-item.dialog">
            <FloatingFocusManager context={&focus} disabled={!is_topmost} returnFocus={returns}
                initialFocus={InitialFocus::from(focus.refs.floating)} getInsideElements={inside}>
                {POPOUT_KEY.provide(Some(key), POPOUT_RESIZE_POSITION_CONTEXT.provide(Some(resizing), content))}
            </FloatingFocusManager>
        </div>
    }
}
