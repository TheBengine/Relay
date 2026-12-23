// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Scroller.tsx

use super::scroller_handle::Mover;
use super::scroller_track::ScrollerTrack;
use super::use_scroller_thumb::{use_scroller_thumb, ScrollerThumbOptions};
use super::{Resized, ScrollAxis, ScrollOverflow, Scrollbar, ScrollbarTrackMode, ScrollerHandle};
use crate::utils::window_focus_interaction_guard::{can_use_window_focused_hover_controls, on_window_hover_controls_change};
use css::Scroller as styles;
use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::{Element, ResizeObserverEntry};
use view::MutationWatch;

const LINE_DELTA_PX: f64 = 16.0;
const KEYBOARD_SCROLL_IGNORED_TARGET_SELECTOR: &str =
    r#"a[href],input,textarea,select,[contenteditable=""],[contenteditable="true"],button,[role="button"]"#;

fn wheel_delta_in_pixels(raw: f64, delta_mode: u32, viewport_size: f64) -> f64 {
    match delta_mode {
        web::WheelEvent::DOM_DELTA_LINE => raw * LINE_DELTA_PX,
        web::WheelEvent::DOM_DELTA_PAGE => raw * viewport_size,
        _ => raw,
    }
}

fn is_scroll_intent(event: &KeyboardEvent) -> bool {
    let scrolls = matches!(
        event.key().as_str(),
        "ArrowDown" | "ArrowLeft" | "ArrowRight" | "ArrowUp" | "End" | "Home" | "PageDown" | "PageUp" | " " | "Space" | "Spacebar"
    );
    let ignored = || event.target_element()?.closest(KEYBOARD_SCROLL_IGNORED_TARGET_SELECTOR).ok()?;
    scrolls && ignored().is_none()
}

// TODO(join): `use crate::focus_ring::FocusRingScope` instead, once it is there.
#[component]
fn FocusRingScope(container_ref: Ref<Option<HtmlElement>>, children: Node) -> Node {
    let _ = container_ref;
    children
}

/// Tells `run` when a child of `content` changes its size, whichever children there are.
#[derive(Clone)]
struct ChildWatch {
    content: HtmlElement,
    watch: Rc<ResizeWatch>,
    observed: Rc<RefCell<Vec<Element>>>,
}

impl ChildWatch {
    fn sync(&self) {
        let children = self.content.children();
        let current: Vec<Element> = (0..children.length()).filter_map(|i| children.item(i)).collect();
        let old = self.observed.replace(current.clone());
        let observer = self.watch.observer();
        old.iter().filter(|child| !current.contains(child)).for_each(|child| observer.unobserve(child));
        current.iter().filter(|child| !old.contains(child)).for_each(|child| observer.observe(child));
    }
}

/// A box that scrolls, with the window's own scrollbar.
///
/// `handle={use_scroller()}` moves it ([`ScrollerHandle`]); `ref={}` is the
/// element that scrolls. What else the source hands on to that element goes in
/// `data-*`, `aria-*`, or `{..Attrs::new().on("click", ...)}`.
#[component]
pub fn Scroller(
    children: Node,
    handle: Option<ScrollerHandle>,
    class_name: Option<Str>,
    content_class_name: Option<Str>,
    #[default(ScrollAxis::Vertical)] orientation: ScrollAxis,
    #[default(ScrollOverflow::Auto)] overflow: ScrollOverflow,
    /// The scrollbar shows only while the pointer is here or it moves.
    #[default(true)]
    fade: bool,
    #[default(Scrollbar::Thin)] scrollbar: Scrollbar,
    #[default(true)] show_track: bool,
    hide_thumb_when_window_blurred: bool,
    #[default(ScrollbarTrackMode::Overlay)] scrollbar_track_mode: ScrollbarTrackMode,
    style: Option<Style>,
    estimated_content_size: Option<f64>,
    on_scroll: Option<Callback<AnyEvent>>,
    on_key_down: Option<Callback<KeyboardEvent>>,
    on_mouse_leave: Option<Callback<MouseEvent>>,
    on_touch_start: Option<Callback<TouchEvent>>,
    on_wheel: Option<Callback<WheelEvent>>,
    /// The user takes over: wheel, finger, key or scrollbar.
    on_scroll_intent: Option<Callback>,
    on_resize: Option<Callback<(ResizeObserverEntry, Resized)>>,
    on_copy: Option<Callback<ClipboardEvent>>,
    role: Option<Str>,
    dir: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let scroll_ref = use_ref(|| None::<HtmlElement>);
    let content_ref = use_ref(|| None::<HtmlElement>);
    let root_ref = use_ref(|| None::<HtmlElement>);
    let scroll_timeout = use_ref(|| None::<Timer>);
    let has_painted = use_ref(|| false);
    let thumb_refresh = use_ref(|| None::<Frame>);
    let on_resize_ref = use_ref(|| None::<Callback<(ResizeObserverEntry, Resized)>>);
    let is_hovered = use_state(|| false);
    let is_scrolling = use_state(|| false);
    let is_window_blurred = use_state(|| false);
    let min_thumb_size = if scrollbar == Scrollbar::Regular { 40.0 } else { 24.0 };
    let options = ScrollerThumbOptions { orientation, overflow, min_thumb_size, scroll_ref, show_track };
    let thumb = use_scroller_thumb(options);
    on_resize_ref.set(on_resize);
    let mover = Mover { orientation, scroll_ref, thumb, spring: use_ref(|| None) };

    let user_takes_over = with!((on_scroll_intent) move || {
        mover.cancel();
        if let Some(on_scroll_intent) = &on_scroll_intent {
            on_scroll_intent.run();
        }
    });
    let schedule_thumb_refresh = move || {
        if show_track && thumb_refresh.with(Option::is_none) {
            thumb_refresh.set(Some(Frame::next(move |_| {
                thumb_refresh.set(None);
                thumb.refresh();
            })));
        }
    };
    let resized = move |entries: Vec<ResizeObserverEntry>, which: Resized| {
        schedule_thumb_refresh();
        for entry in entries {
            if let Some(on_resize) = on_resize_ref.get() {
                on_resize.call((entry, which));
            }
        }
    };

    use_layout_effect(options, move || {
        let (container, content) = (scroll_ref.get()?, content_ref.get()?);
        let border_box = web::ResizeObserverOptions::new();
        border_box.set_box(web::ResizeObserverBoxOptions::BorderBox);
        let container_watch = ResizeWatch::new(&[], move |entries| resized(entries, Resized::Container));
        let content_watch = ResizeWatch::new(&[], move |entries| resized(entries, Resized::Content));
        let children = ChildWatch {
            content: content.clone(),
            watch: Rc::new(ResizeWatch::new(&[], move |entries| resized(entries, Resized::Content))),
            observed: Rc::default(),
        };
        let child_sync = Rc::new(RefCell::new(None::<Frame>));
        let child_list = web::MutationObserverInit::new();
        child_list.set_child_list(true);
        child_list.set_subtree(true);
        let child_list_watch = MutationWatch::new(&content, &child_list, with!((children, child_sync) move |_| {
            if child_sync.borrow().is_some() {
                return;
            }
            let again = Rc::downgrade(&child_sync);
            child_sync.replace(Some(Frame::next(with!((children) move |_| {
                let done = again.upgrade().and_then(|again| again.take());
                children.sync();
                thumb.refresh();
                drop(done);
            }))));
        }));
        container_watch.observer().observe_with_options(&container, &border_box);
        content_watch.observer().observe_with_options(&content, &border_box);
        children.sync();
        thumb.refresh();
        Some(move || {
            thumb_refresh.set(None);
            child_sync.take();
            drop((container_watch, content_watch, children, child_list_watch));
        })
    });
    use_effect(options, move || {
        thumb.refresh();
        schedule_thumb_refresh();
        move || thumb_refresh.set(None)
    });
    use_effect((), move || move || mover.cancel());
    use_effect((), move || move || scroll_timeout.set(None));
    use_effect((), move || Frame::next(move |_| has_painted.set(true)));
    use_effect(hide_thumb_when_window_blurred, move || {
        if !hide_thumb_when_window_blurred {
            is_window_blurred.set(false);
            return None;
        }
        let update = move |_: web::Event| is_window_blurred.set(!dom::document().has_focus().unwrap_or(true));
        is_window_blurred.set(!dom::document().has_focus().unwrap_or(true));
        Some(vec![
            Listener::new(&dom::window(), "blur", update),
            Listener::new(&dom::window(), "focus", update),
            Listener::new(&dom::document(), "visibilitychange", update),
        ])
    });
    use_layout_effect((handle, options), move || {
        handle.map(|handle| {
            handle.set(Some(mover));
            move || handle.set(None)
        })
    });
    use_effect(orientation, move || {
        let scroll = scroll_ref.get().filter(|_| !orientation.is_vertical())?;
        Some(Listener::with(&scroll.clone(), "wheel", Listen::ACTIVE, move |event: web::WheelEvent| {
            let (x, y) = (event.delta_x(), event.delta_y());
            if event.ctrl_key() || event.shift_key() || y.abs() <= x.abs() {
                return;
            }
            let width = f64::from(scroll.client_width());
            let max_scroll_left = f64::from(scroll.scroll_width()) - width;
            let left = dom::scroll_left(&scroll);
            let next = (left + wheel_delta_in_pixels(y, event.delta_mode(), width)).max(0.0).min(max_scroll_left);
            if max_scroll_left <= 0.0 || next == left {
                return;
            }
            event.prevent_default();
            dom::set_scroll_left(&scroll, next);
        }))
    });
    use_effect((), move || {
        let sync = move || {
            let over = || root_ref.get().is_some_and(|root| root.matches(":hover").unwrap_or(false));
            is_hovered.set(can_use_window_focused_hover_controls() && over());
        };
        (on_window_hover_controls_change(sync), Listener::new(&dom::window(), "blur", move |_: web::Event| sync()))
    });

    let handle_scroll = move |event: AnyEvent| {
        if fade && show_track && has_painted.get() {
            is_scrolling.set(true);
            scroll_timeout.set(Some(Timer::after(1000, move || is_scrolling.set(false))));
        }
        schedule_thumb_refresh();
        if let Some(on_scroll) = &on_scroll {
            on_scroll.call(event);
        }
    };
    let handle_wheel = with!((user_takes_over) move |event: WheelEvent| {
        user_takes_over();
        if let Some(on_wheel) = &on_wheel {
            on_wheel.call(event);
        }
    });
    let handle_touch_start = with!((user_takes_over) move |event: TouchEvent| {
        user_takes_over();
        if let Some(on_touch_start) = &on_touch_start {
            on_touch_start.call(event);
        }
    });
    let handle_key_down = with!((user_takes_over) move |event: KeyboardEvent| {
        if is_scroll_intent(&event) {
            user_takes_over();
        }
        if let Some(on_key_down) = &on_key_down {
            on_key_down.call(event);
        }
    });
    let handle_track_wheel = with!((user_takes_over) move |event: WheelEvent| {
        let Some(scroll) = scroll_ref.get() else { return };
        user_takes_over();
        let viewport = f64::from(orientation.pick(scroll.client_width(), scroll.client_height()));
        let (x, y) = (event.delta_x(), event.delta_y());
        let raw = if orientation.is_vertical() || x == 0.0 { y } else { x };
        let delta = wheel_delta_in_pixels(raw, event.delta_mode(), viewport);
        if delta == 0.0 {
            return;
        }
        if event.cancelable() {
            event.prevent_default();
        }
        mover.set_position(&scroll, mover.position(&scroll) + delta);
    });
    let handle_track_pointer_down = with!((user_takes_over) move |event: PointerEvent| {
        user_takes_over();
        thumb.track_pointer_down(&event);
    });
    let handle_thumb_pointer_down = move |event: PointerEvent| {
        user_takes_over();
        thumb.thumb_pointer_down(&event);
    };
    let handle_mouse_leave = move |event: MouseEvent| {
        is_hovered.set(false);
        if let Some(on_mouse_leave) = &on_mouse_leave {
            on_mouse_leave.call(event);
        }
    };

    let shown_along = match overflow {
        ScrollOverflow::Scroll => "scroll",
        ScrollOverflow::Auto => "auto",
        ScrollOverflow::Hidden => "hidden",
    };
    let vertical = orientation.is_vertical();
    let scroller_style = style
        .unwrap_or_default()
        .with("overflow-y", if vertical { shown_along } else { "hidden" })
        .with("overflow-x", if vertical { "hidden" } else { shown_along });
    let content_style = estimated_content_size.filter(|size| size.is_finite()).map(|size| {
        style! { orientation.pick("min-width", "min-height") => px(size.floor().max(0.0)) }
    });
    let regular = scrollbar == Scrollbar::Regular;
    let is_dragging = thumb.is_dragging();
    let has_track = show_track && thumb.state().has_track;
    let is_track_visible = has_track
        && !(hide_thumb_when_window_blurred && is_window_blurred.get())
        && (!fade || is_hovered.get() || is_scrolling.get() || is_dragging);
    let track_ref = use_callback(options, move |element| thumb.set_track_element(element));
    let thumb_ref = use_callback(orientation, move |element| thumb.set_thumb_element(element));
    jsx! {
        <div
            role="group"
            className={cx![
                styles::scrollerWrap,
                (!vertical, styles::horizontal),
                (regular, styles::regular),
                (scrollbar_track_mode == ScrollbarTrackMode::Reserve, styles::scrollbarReserve),
            ]}
            ref={root_ref}
            onMouseEnter={move || is_hovered.set(can_use_window_focused_hover_controls())}
            onMouseLeave={handle_mouse_leave}
            data-flx="ui.scroller.group"
        >
            <FocusRingScope containerRef={root_ref}>
                <div
                    ref={scroll_ref}
                    role={role.unwrap_or("group".into())}
                    data-fluxer-scroll-container="true"
                    className={cx![
                        styles::scroller,
                        class_name,
                        (regular, styles::regular),
                        (is_dragging, styles::dragging),
                    ]}
                    style={scroller_style}
                    dir={dir.or((!vertical).then(|| "ltr".into()))}
                    onScroll={handle_scroll}
                    onKeyDown={handle_key_down}
                    onTouchStart={handle_touch_start}
                    onWheel={handle_wheel}
                    onCopy={on_copy}
                    tabIndex={-1}
                    data-flx="ui.scroller.group.scroller-key-down"
                    {..rest}
                >
                    <div
                        className={cx![styles::scrollerChildren, content_class_name]}
                        ref={content_ref}
                        style={content_style}
                        data-scroller-has-track={has_track.then_some("true")}
                        data-flx="ui.scroller.scroller-children"
                    >
                        {children}
                    </div>
                </div>
                <ScrollerTrack
                    orientation={orientation}
                    scrollbar={scrollbar}
                    hasTrack={has_track}
                    isVisible={is_track_visible}
                    animateVisibility={fade}
                    isDragging={is_dragging}
                    trackRef={track_ref}
                    thumbRef={thumb_ref}
                    onTrackPointerDown={handle_track_pointer_down}
                    onThumbPointerDown={handle_thumb_pointer_down}
                    onWheel={handle_track_wheel}
                    data-flx="ui.scroller.scroller-track"
                />
            </FocusRingScope>
        </div>
    }
}
