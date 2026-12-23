// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popover/PopoverPopout.tsx

use super::popover_utils::*;
use super::*;
use crate::state::{keyboard_mode, popouts};
use crate::tooltip::{Tooltip, TooltipPosition};
use crate::utils::window_focus_interaction_guard::{can_use_window_focused_hover_controls, on_window_hover_controls_change};
use crate::utils::{in_next_frame, later};
use css::PopoverPopout as styles;
use std::rc::Rc;
use view::web::Element;
use view::LazyText;

#[derive(Clone, Copy, PartialEq)]
enum OpenMode {
    Click,
    Hover,
}

fn has_selection_inside(target: &Element) -> bool {
    let selection = target.owner_document().and_then(|document| document.get_selection().ok().flatten());
    selection.filter(|selection| !selection.is_collapsed()).is_some_and(|selection| {
        [selection.anchor_node(), selection.focus_node()].into_iter().flatten().any(|node| target.contains(Some(&node)))
    })
}

fn schedule_menu_item_focus(key: Str, last: bool, document: web::Document) {
    let focus = move || document.get_element_by_id(&key).is_some_and(|root| focus_menu_item(&root, last));
    in_next_frame(move || {
        if !focus() {
            view::set_timeout(0, move || {
                focus();
            });
        }
    });
}

fn is_activation_key(key: &str) -> bool {
    matches!(key, "Enter" | " " | "Space" | "Spacebar")
}

/// The options as of the last render, and what goes on.
#[derive(Clone, Copy)]
struct Opener {
    options: Ref<Option<Options>>,
    target: Ref<Option<HtmlElement>>,
    on_trigger: Ref<bool>,
    on_content: Ref<bool>,
    hover_timer: Ref<Option<Timer>>,
    close_timer: Ref<Option<Timer>>,
    click_start: Ref<Option<ClickStart>>,
    mode: Ref<Option<OpenMode>>,
}

#[derive(Clone)]
struct Options {
    id: Str,
    /// Everything but what belongs to one opening.
    popout: Rc<dyn Fn(&HtmlElement) -> PopoutDefinition>,
    freezes: bool,
    hover_delay: Option<i32>,
    hover_close_delay: i32,
}

impl Opener {
    fn clear_timers(self) {
        later((self.hover_timer.take(), self.close_timer.take()));
    }

    fn close(self, event: Option<web::Event>) {
        let (Some(options), Some(target)) = (self.options.get(), self.target.get()) else { return };
        let popout = (options.popout)(&target);
        if popout.on_close_request.as_ref().is_some_and(|may_close| !may_close.call(event)) {
            return;
        }
        self.mode.set(None);
        self.clear_timers();
        let returns = popouts().should_return_focus(&options.id);
        popouts().request_close(&options.id);
        if let Some(to) = popout.return_focus_ref.as_ref().filter(|_| returns).and_then(ElementRef::get) {
            let _ = to.unchecked_ref::<HtmlElement>().focus();
        }
    }

    fn schedule_close(self) {
        let ms = self.options.with(|options| options.as_ref().map_or(300, |options| options.hover_close_delay));
        later(self.close_timer.replace(Some(Timer::after(ms, move || {
            later(self.close_timer.take());
            let Some(id) = self.options.with(|options| options.as_ref().map(|options| options.id.clone())) else { return };
            let is_left = !self.on_trigger.get() && !self.on_content.get();
            if self.mode.get() == Some(OpenMode::Hover) && is_left && !untracked(|| popouts().has_dependents(&id)) {
                self.close(None);
            }
        }))));
    }

    fn open(self, mode: OpenMode) {
        let (Some(options), Some(target)) = (self.options.get(), self.target.get()) else { return };
        let is_open = untracked(|| popouts().is_open(&options.id));
        if mode == OpenMode::Hover && is_open {
            return;
        }
        let hovers = options.hover_delay.is_some();
        let by_hover = mode == OpenMode::Hover && hovers;
        self.mode.set(Some(if by_hover { OpenMode::Hover } else { OpenMode::Click }));
        let mut popout = (options.popout)(&target);
        let on_open = popout.on_open.clone();
        if options.freezes {
            popout.frozen_target_rect = Some(target.get_bounding_client_rect().into());
        }
        popout.hover_mode = by_hover;
        popout.disable_backdrop |= hovers;
        if by_hover {
            popout.on_content_mouse_enter = Some(Callback::new(move |()| {
                self.on_content.set(true);
                later(self.close_timer.take());
            }));
            popout.on_content_mouse_leave = Some(Callback::new(move |()| {
                self.on_content.set(false);
                self.schedule_close();
            }));
        }
        if is_open {
            popout.on_open = None;
        }
        popouts().open(popout);
        // Told twice, as in the source.
        if let Some(on_open) = on_open.filter(|_| !is_open) {
            on_open.run();
        }
    }

    fn toggle(self) {
        let Some(options) = self.options.get() else { return };
        let is_open = untracked(|| popouts().is_open(&options.id) && !popouts().is_closing(&options.id));
        if !is_open {
            self.open(OpenMode::Click);
        } else if options.hover_delay.is_some() && self.mode.get() == Some(OpenMode::Hover) {
            self.clear_timers();
            self.open(OpenMode::Click);
        } else {
            self.close(None);
        }
    }

    fn hover(self, enters: bool) {
        let Some(delay) = self.options.with(|options| options.as_ref().and_then(|options| options.hover_delay)) else { return };
        self.clear_timers();
        self.on_trigger.set(enters);
        if self.mode.get() == Some(OpenMode::Click) {
            return;
        }
        if !enters || !can_use_window_focused_hover_controls() {
            self.schedule_close();
            return;
        }
        self.hover_timer.set(Some(Timer::after(delay, move || {
            later(self.hover_timer.take());
            if can_use_window_focused_hover_controls() {
                self.open(OpenMode::Hover);
            }
        })));
    }

    /// Opens a menu with an arrow key and goes to its first or last item.
    fn menu_arrow(self, e: &KeyboardEvent, opens_menu: bool, is_open: bool, id: &Str) -> bool {
        let is_plain = !(e.meta_key() || e.alt_key() || e.ctrl_key() || e.shift_key());
        if e.default_prevented() || !opens_menu || !is_plain || !matches!(e.key().as_str(), "ArrowDown" | "ArrowUp") {
            return false;
        }
        e.prevent_default();
        e.stop_propagation();
        if !is_open {
            self.open(OpenMode::Click);
        }
        let document = e.current_target().owner_document().unwrap_or_else(dom::document);
        schedule_menu_item_focus(id.clone(), e.key() == "ArrowUp", document);
        true
    }

    /// For what is no button; a button makes a click of these keys itself.
    fn activation_key(self, e: &KeyboardEvent) {
        let is_plain = !(e.meta_key() || e.alt_key() || e.ctrl_key() || e.shift_key());
        let is_native = e.current_target().matches("button,a,input,textarea,summary").unwrap_or(false);
        if !e.default_prevented() && is_activation_key(&e.key()) && is_plain && !is_native {
            e.prevent_default();
            e.stop_propagation();
            self.toggle();
        }
    }
}

/// Opens `render` beside its only child when that is clicked, or with `hoverDelay` also when the pointer stays on it.
/// Needs a [`Popouts`] on the page.
#[component]
pub fn Popout(
    render: Option<Callback<PopoutRender, Node>>,
    #[default(Placement::BOTTOM)] position: Placement,
    depends_on: Option<Str>,
    /// Only the one of the first render counts.
    unique_id: Option<Str>,
    tooltip: Option<LazyText>,
    #[default(TooltipPosition::Top)] tooltip_position: TooltipPosition,
    #[default(0)] tooltip_delay: i32,
    #[default(0.0)] tooltip_nudge: f64,
    z_index_boost: Option<i32>,
    #[default(true)] should_auto_update: bool,
    freeze_position: bool,
    #[default(8.0)] offset_main_axis: f64,
    #[default(0.0)] offset_cross_axis: f64,
    ignore_titlebar_boundary: bool,
    #[default(PopoutAnimation::Smooth)] animation_type: PopoutAnimation,
    #[default(true)] constrain_height: bool,
    container_class: Option<Str>,
    hover_delay: Option<i32>,
    #[default(300)] hover_close_delay: i32,
    /// `subscribeTo` with `subscribeFilter`: is given what opens and closes it, answers how to be told no more.
    subscribe: Option<Callback<Callback, Cleanup>>,
    on_open: Option<Callback>,
    on_close: Option<Callback>,
    on_close_request: Option<Callback<Option<web::Event>, bool>>,
    return_focus_ref: Option<ElementRef>,
    disable_backdrop: bool,
    keep_open_on_target_unmount: bool,
    should_open_on_click: Option<Callback<MouseEvent, bool>>,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let id = use_memo((), || unique_id.filter(|id| !id.is_empty()).unwrap_or_else(next_popout_key));
    let parent = use_context(&POPOUT_KEY);
    let is_open = use_computed((), with!((id) move || popouts().is_open(&id)));
    let opener = Opener {
        options: use_ref(|| None),
        target: use_ref(|| None),
        on_trigger: use_ref(|| false),
        on_content: use_ref(|| false),
        hover_timer: use_ref(|| None),
        close_timer: use_ref(|| None),
        click_start: use_ref(|| None),
        mode: use_ref(|| None),
    };
    let draw = render.clone().unwrap_or_else(|| Callback::new(|_| Node::Empty));
    let make = with!((id) move |target: &HtmlElement| PopoutDefinition {
        depends_on: depends_on.clone().or_else(|| parent.clone()),
        z_index_boost,
        should_auto_update,
        offset_main_axis,
        offset_cross_axis,
        ignore_titlebar_boundary,
        animation_type,
        constrain_height,
        container_class: container_class.clone(),
        on_open: on_open.clone(),
        on_close: on_close.clone(),
        on_close_request: on_close_request.clone(),
        return_focus_ref: return_focus_ref.clone(),
        disable_backdrop,
        keep_open_on_target_unmount,
        ..PopoutDefinition::new(id.clone(), position, target, with!((draw) move |given| draw.call(given)))
    });
    opener.options.set(Some(Options {
        id: id.clone(),
        popout: Rc::new(make),
        freezes: freeze_position,
        hover_delay,
        hover_close_delay,
    }));
    use_effect((), with!((id) move || rx::autorun(with!((id) move || {
        if !popouts().is_open(&id) {
            opener.mode.set(None);
        }
    }))));
    use_effect((), with!((id) move || move || {
        opener.clear_timers();
        schedule_popout_portal_cleanup(&id);
    }));
    use_effect(hover_delay.is_some(), move || {
        hover_delay.map(|_| {
            let check = move || {
                if !can_use_window_focused_hover_controls() && opener.mode.get() == Some(OpenMode::Hover) {
                    opener.on_trigger.set(false);
                    opener.on_content.set(false);
                    opener.clear_timers();
                    opener.close(None);
                }
            };
            (on_window_hover_controls_change(check), Listener::new(&dom::window(), "blur", move |_: web::Event| check()))
        })
    });
    use_effect(subscribe.clone(), move || {
        subscribe.map_or(Cleanup::NONE, |subscribe| subscribe.call(Callback::new(move |()| opener.toggle())))
    });

    let child = children.only();
    if child.is_empty() {
        let given = PopoutRender { popout_key: id, on_close: Callback::new(move |()| opener.close(None)) };
        return render.filter(|_| is_open).map_or(Node::Empty, |render| render.call(given));
    }
    if !matches!(child, Node::Element(_) | Node::Component(_)) {
        return Node::Empty;
    }
    let own = child.attrs();
    let popup = own.text("aria-haspopup").unwrap_or_else(|| "true".into());
    let opens_menu = popup == "menu";
    let mut more = Attrs::new()
        .set("aria-expanded", if is_open { "true" } else { "false" })
        .set("aria-controls", if is_open { Some(id.clone()) } else { own.text("aria-controls") })
        .set("aria-haspopup", popup);
    if let Some(LazyText::Text(text)) = tooltip.as_ref().filter(|_| own.text("aria-label").is_none_or(|label| label.is_empty())) {
        more = more.set("aria-label", text.clone());
    }
    let on_key_down = own.handler("keydown");
    let more = more
        .also_on("click", move |e: MouseEvent| {
            let target = e.current_target();
            let opens = !is_drag_click(opener.click_start.take(), &e)
                && (e.detail() > 1 || !has_selection_inside(&target))
                && should_open_on_click.as_ref().is_none_or(|opens| opens.call(e.clone()));
            if opens {
                e.prevent_default();
                e.stop_propagation();
                opener.toggle();
            }
        })
        .also_on("mousedown", move |e: MouseEvent| {
            opener.click_start.set(Some(ClickStart { x: e.client_x(), y: e.client_y(), button: e.button() }));
        })
        .also_on("mouseenter", move || opener.hover(true))
        .also_on("mouseleave", move || opener.hover(false))
        .on("keydown", with!((id) move |e: KeyboardEvent| {
            if opener.menu_arrow(&e, opens_menu, is_open, &id) {
                return;
            }
            opener.activation_key(&e);
            if e.key() == "Escape" && is_open {
                e.prevent_default();
                e.stop_propagation();
                opener.close(None);
            }
            if let Some(own) = &on_key_down {
                own.call(e.fired());
            }
        }))
        .also_on("focusin", move || {
            if untracked(|| keyboard_mode().enabled()) {
                opener.hover(true);
            }
        })
        .also_on("focusout", move |e: FocusEvent| {
            let to = e.related_target().map(|to| to.unchecked_into::<web::Node>());
            if !e.current_target().contains(to.as_ref()) {
                opener.hover(false);
            }
        });
    // Of what somebody put on it only the `ref` counts, as in the source.
    let refs = rest.get("ref").map_or(Attrs::new(), |refs| Attrs::new().set("ref", refs.clone())).refer(opener.target);
    let trigger = if child.takes_attrs() {
        child.with_attrs(more.merge(refs))
    } else {
        jsx! {
            <span className={styles::triggerWrapper} {..refs} data-flx="ui.popover.popout.trigger-wrapper">{child.with_attrs(more)}</span>
        }
    };
    match tooltip {
        Some(text) => jsx! {
            <Tooltip text={text} position={tooltip_position} delay={tooltip_delay} nudge={tooltip_nudge}>{trigger}</Tooltip>
        },
        None => trigger,
    }
}
