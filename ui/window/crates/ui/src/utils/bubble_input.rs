// SPDX-License-Identifier: AGPL-3.0-or-later
// After @radix-ui/react-checkbox, react-switch and react-radio-group: what the three have in common.

//! The controls are buttons. Inside a form each has a hidden `<input>` beside it,
//! so that the form hears `change` and `click` as from a field of its own.

use view::prelude::*;
use view::web::{HtmlFormElement, HtmlInputElement, ResizeObserverBoxOptions, ResizeObserverOptions, ResizeObserverSize};

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct UserClick {
    /// Two clicks are never the same.
    count: u32,
    requested: bool,
    stopped: bool,
}

/// What a control and its hidden input know of each other.
#[derive(Clone, Copy)]
pub(crate) struct Bubble {
    pub control: State<Option<HtmlElement>>,
    input: State<Option<HtmlInputElement>>,
    click: State<Option<UserClick>>,
}

pub(crate) fn use_bubble() -> Bubble {
    Bubble { control: use_state(|| None), input: use_state(|| None), click: use_state(|| None) }
}

impl Bubble {
    pub fn is_form_control(self) -> bool {
        self.control.with(|control| control.as_ref().is_some_and(|c| c.closest("form").ok().flatten().is_some()))
    }

    /// Call it before the change is told; the hidden input then clicks in the control's place.
    pub fn clicked(self, e: &MouseEvent, requested: bool) {
        let count = rx::untracked(|| self.click.get()).map_or(0, |click| click.count + 1);
        self.click.set(Some(UserClick { count, requested, stopped: e.is_propagation_stopped() }));
    }

    pub fn stop(self, e: &MouseEvent) {
        if self.input.with(Option::is_some) && self.is_form_control() && !e.is_propagation_stopped() {
            e.stop_propagation();
        }
    }
}

/// `reset` runs when the form the control stands in is reset.
pub(crate) fn use_form_reset(control: State<Option<HtmlElement>>, reset: impl Fn() + 'static) {
    let reset = use_latest(move |()| reset());
    use_effect(control.get(), move || {
        let form: HtmlFormElement = control.get()?.closest("form").ok()??.dyn_into().ok()?;
        Some(Listener::new(&form, "reset", move |_: web::Event| reset.run()))
    });
}

/// Width and height with the border.
fn use_size(element: Option<HtmlElement>) -> Option<(f64, f64)> {
    let size = use_state(|| None::<(f64, f64)>);
    let frame = use_ref(|| None::<Frame>);
    use_layout_effect(element.clone(), move || {
        let Some(element) = element else {
            size.set(None);
            return None;
        };
        size.set(Some((f64::from(element.offset_width()), f64::from(element.offset_height()))));
        let watch = ResizeWatch::new(&[], move |entries| {
            let Some(entry) = entries.first() else { return };
            let measured = entry.border_box_size().get(0).dyn_into::<ResizeObserverSize>();
            let measured = measured.map(|size| (size.inline_size(), size.block_size()));
            frame.set(Some(Frame::next(move |_| {
                if let Ok(measured) = measured {
                    size.set(Some(measured))
                }
            })));
        });
        let options = ResizeObserverOptions::new();
        options.set_box(ResizeObserverBoxOptions::BorderBox);
        watch.observer().observe_with_options(&element, &options);
        Some((watch, move || frame.set(None)))
    });
    size.get()
}

/// Sets what is ticked behind the back of `view`, which so takes the click for the user's.
fn tick(input: &HtmlInputElement, checked: bool) {
    let own = js_sys::Object::get_prototype_of(input);
    let set = js_sys::Object::get_own_property_descriptor(&own, &"checked".into());
    if let Ok(set) = js_sys::Reflect::get(&set, &"set".into()).and_then(JsCast::dyn_into::<js_sys::Function>) {
        let _ = set.call1(input, &checked.into());
    }
}

fn dispatch_click(input: &HtmlInputElement, bubbles: bool) {
    let init = web::EventInit::new();
    init.set_bubbles(bubbles);
    if let Ok(event) = web::Event::new_with_event_init_dict("click", &init) {
        let _ = input.dispatch_event(&event);
    }
}

#[component]
pub(crate) fn BubbleInput(kind: &'static str, bubble: Bubble, checked: bool, disabled: bool, value: Str) -> Node {
    let size = use_size(bubble.control.get());
    let is_program = use_ref(|| false);
    let was_checked = use_ref(|| checked);
    let handled = use_ref(|| bubble.click.get());
    let pending = use_ref(|| None::<UserClick>);
    let (input, click) = (bubble.input.get(), bubble.click.get());
    use_effect((input.clone(), checked, click), move || {
        let Some(input) = input else { return };
        let changed = was_checked.replace(checked) != checked;
        let handled = handled.replace(click);
        match click.filter(|_| click != handled) {
            Some(click) => {
                pending.set((!changed).then_some(click));
                if changed {
                    tick(&input, checked);
                }
                dispatch_click(&input, !click.stopped);
            }
            None if changed => {
                // The change came later than its click, or without one.
                let late = pending.take().filter(|click| click.requested == checked);
                is_program.set(true);
                tick(&input, checked);
                dispatch_click(&input, !late.is_some_and(|click| click.stopped));
                is_program.set(false);
            }
            None => {}
        }
    });
    let first = use_ref(|| checked).get();
    let set_input = use_callback((), move |element: Option<web::Element>| {
        bubble.input.set(element.map(JsCast::unchecked_into));
    });
    jsx! {
        <input
            type={kind}
            aria-hidden={true}
            defaultChecked={first}
            disabled={disabled}
            value={value}
            tabIndex={-1}
            ref={set_input}
            onClick={move |e: MouseEvent| {
                if is_program.get() {
                    e.stop_propagation();
                }
            }}
            style={style! {
                "width" => size.map(|size| px(size.0)),
                "height" => size.map(|size| px(size.1)),
                "position" => "absolute",
                "pointer-events" => "none",
                "opacity" => 0,
                "margin" => px(0),
                "transform" => "translateX(-100%)",
            }}
        />
    }
}

/// `CheckboxPrimitive.Root` and `SwitchPrimitive.Root`, by their `role`.
#[component]
pub(crate) fn ToggleButton(
    role: &'static str,
    checked: bool,
    disabled: bool,
    on_checked_change: Callback<bool>,
    children: Node,
    #[rest] mut rest: Attrs,
) -> Node {
    let bubble = use_bubble();
    let first = use_ref(|| checked);
    let change = with!((on_checked_change) move |next: bool| {
        if next != checked {
            on_checked_change.call(next)
        }
    });
    use_form_reset(bubble.control, with!((change) move || change(first.get())));
    let set_control = use_callback((), move |element: Option<web::Element>| {
        bubble.control.set(element.map(JsCast::unchecked_into));
    });
    let on_click = rest.take_handler("click");
    let on_key_down = rest.take_handler("keydown");
    let click = move |e: MouseEvent| {
        if let Some(on_click) = &on_click {
            on_click.call(e.fired());
        }
        if !e.default_prevented() {
            bubble.clicked(&e, !checked);
            change(!checked);
            bubble.stop(&e);
        }
    };
    let key_down = move |e: KeyboardEvent| {
        if let Some(on_key_down) = &on_key_down {
            on_key_down.call(e.fired());
        }
        if role == "checkbox" && e.key() == "Enter" {
            e.prevent_default();
        }
    };
    jsx! { <>
        <button
            type="button"
            role={role}
            aria-checked={checked}
            data-state={state_name(checked)}
            data-disabled={disabled.then_some("")}
            disabled={disabled}
            value="on"
            {..rest}
            ref={set_control}
            onKeyDown={key_down}
            onClick={click}
        >
            {children}
        </button>
        {bubble.is_form_control().then(|| jsx! {
            <BubbleInput kind={"checkbox"} bubble={bubble} checked={checked} disabled={disabled} value="on" />
        })}
    </> }
}

/// `data-state`
pub(crate) fn state_name(checked: bool) -> &'static str {
    if checked { "checked" } else { "unchecked" }
}
