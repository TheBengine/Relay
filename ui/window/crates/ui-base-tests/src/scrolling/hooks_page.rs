// SPDX-License-Identifier: AGPL-3.0-or-later

//! The shared hooks, driven by `cmd`; oracle/scrolling_hooks.tsx shows the same with the original ones.

use crate::log;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui_base::hooks::*;
use ui_base::utils::input_focus::{connect_focus_blockers, FocusBlockers};
use view::prelude::*;
use view::web::Element;

type Run = Rc<dyn Fn(&str)>;
thread_local! {
    static ACTIONS: RefCell<Vec<(&'static str, Run)>> = const { RefCell::new(Vec::new()) };
    static MODAL: Cell<bool> = const { Cell::new(false) };
    static SWITCHER: Cell<bool> = const { Cell::new(false) };
}

fn action(name: &'static str, run: impl Fn(&str) + 'static) {
    ACTIONS.with_borrow_mut(|all| {
        all.retain(|(known, _)| *known != name);
        all.push((name, Rc::new(run)));
    });
}

fn use_value<T: Clone + PartialEq + 'static>(name: &'static str, first: T, read: fn(&str) -> T) -> T {
    let value = use_state(|| first);
    action(name, move |text| value.set(read(text)));
    value.get()
}

fn words(text: &str) -> Rc<Vec<String>> {
    Rc::new(text.split(',').filter(|word| !word.is_empty()).map(str::to_owned).collect())
}
fn yes(text: &str) -> bool {
    text == "on"
}
fn maybe(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}
fn number(text: &str) -> f64 {
    text.parse().unwrap_or(0.0)
}

#[component]
fn Roving() -> Node {
    let items = use_value("items", words("a,b!,c*,d"), words);
    let enabled = use_value("roving", true, yes);
    let list = use_roving_focus_list(RovingFocus { enabled, ..RovingFocus::new("[data-item]") });
    jsx! {
        <div ref={list} id="roving">
            <input id="field" />
            {items.iter().map(|x| {
                let key = x.chars().next().unwrap_or('?').to_string();
                jsx! {
                    <button key={key.clone()} id={format!("item-{key}")} type="button" data-item="" disabled={x.ends_with('!')}
                        aria-current={x.ends_with('*').then_some("page")}>{x.clone()}</button>
                }
            }).collect::<Vec<_>>()}
        </div>
    }
}

#[component]
fn Cut(id: Str, text: String, vertical: bool, range: bool) -> Node {
    let element = use_ref(|| None::<HtmlElement>);
    let outer = use_state(|| None::<Element>);
    let options = TextOverflow { check_vertical: vertical, measure_text_range: range };
    let cut = use_text_overflow(element, Some(&text), options);
    let plain = use_element_overflow(outer.get(), if vertical { OverflowAxis::Both } else { OverflowAxis::Horizontal });
    let outer_ref = use_callback((), move |element| outer.set(element));
    jsx! {
        <div data-cut={format!("{cut} {plain}")} ref={outer_ref} style={style! { "width" => "var(--w)", "overflow" => "hidden" }}>
            <div id={id} ref={element} style={style! {
                "width" => "var(--w)", "height" => "20px", "font" => "16px/20px monospace", "overflow" => "hidden",
                "white-space" => if vertical { "normal" } else { "nowrap" }, "text-overflow" => "ellipsis",
            }}>{text}</div>
        </div>
    }
}

#[component]
fn Held() -> Node {
    let value = use_value("banner", None, maybe);
    let immediate = use_value("immediate", false, yes);
    let active = use_value("active", false, yes);
    let shown = use_layout_held_until_input(value, immediate);
    use_cleared_on_input(active, || log("cleared"));
    jsx! { <p id="held">{shown.unwrap_or("nothing".into())}</p> }
}

#[component]
fn Deferred() -> Node {
    let items = use_value("order", words("a,b,c"), words);
    let hovering = use_value("over", false, yes);
    let release = use_value("release", String::new(), str::to_owned);
    let shown = use_hover_deferred_ordered_items(items, |x: &String| x.chars().next(), hovering, release);
    jsx! { <p id="order">{shown.join(" ")}</p> }
}

#[component]
fn Anchored() -> Node {
    let above = use_value("above", 100.0, number);
    let anchor = use_scroll_anchor(None, 400.0);
    action("hold", move |_| anchor.hold());
    jsx! {
        <div id="scroll" style={style! { "height" => "200px", "overflow-y" => "auto", "overflow-anchor" => "none" }}>
            <div style={style! { "height" => px(above) }} /><button ref={anchor.element} type="button">"anchor"</button>
            <div style={style! { "height" => "900px" }} />
        </div>
    }
}

#[component]
fn List() -> Node {
    let count = use_value("count", 3.0, number);
    let list = use_list_navigation(count as usize, 1);
    action("go", move |way| list.navigate(match way {
        "up" => NavigationDirection::Up,
        "down" => NavigationDirection::Down,
        "home" => NavigationDirection::Home,
        _ => NavigationDirection::End,
    }));
    action("mouse", move |x| match x.parse() {
        Ok(index) => list.mouse_enter(index),
        Err(_) => list.mouse_leave(),
    });
    action("reset", move |_| list.reset());
    let show = |index: Option<usize>| index.map_or("-1".into(), |index| index.to_string());
    jsx! { <p id="list">{show(list.keyboard_focus_index())} " " {show(list.hover_index())}</p> }
}

rx::store!(fn menu_target() -> Obs<Option<Element>> = Obs::new(None););

#[component]
fn Fields() -> Node {
    let text = use_value("text", "some text".to_owned(), str::to_owned);
    let search = use_ref(|| None::<web::HtmlInputElement>);
    let hovered = use_ref(|| None::<HtmlElement>);
    let end = use_cursor_at_end();
    let (hover, is_hovering) = use_hover(20);
    let menu = use_context_menu_trigger();
    let looks_hovered = use_context_menu_hover_state(hovered, use_value("menus", true, yes));
    use_search_input_autofocus(search);
    let closers = use_ref(Vec::<(String, Callback)>::new);
    action("open", move |x| {
        let name = x.to_owned();
        let close = menu.tracking(Some(Callback::new(move |()| log(format!("closed{name}")))));
        closers.update(|all| all.push((x.to_owned(), close)));
    });
    action("close", move |x| {
        let close = closers.with(|all| all.iter().find(|(name, _)| name == x).map(|(_, close)| close.clone()));
        if let Some(close) = close {
            close.run();
        }
    });
    action("menu", |x| menu_target().set(dom::document().get_element_by_id(x)));
    jsx! {
        <div>
            <input id="search" ref={search} /><input id="end" ref={end} value={text} readOnly={true} />
            <div id="hover" ref={hover} style={style! { "width" => "100px", "height" => "30px" }}>{is_hovering.to_string()}</div>
            <div ref={hovered}><b id="inner">{looks_hovered.to_string()}</b></div><i id="menu">{menu.is_open().to_string()}</i>
        </div>
    }
}

#[component]
fn Loaded() -> Node {
    let input = use_value("load", None, maybe);
    let load = |x: String, signal: web::AbortSignal| async move {
        log(format!("load {x}"));
        let name = x.clone();
        Listener::new(&signal, "abort", move |_: web::Event| log(format!("abort {name}"))).forever();
        let waited = js_sys::Promise::new(&mut |done, _| {
            let _ = dom::window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, 50);
        });
        let _ = wasm_bindgen_futures::JsFuture::from(waited).await;
        if x == "bad" { Err(()) } else { Ok(x.to_uppercase()) }
    };
    let resource = use_debounced_async_resource(input, 40, load, |(), x: &String| log(format!("error {x}")));
    let text = resource.map_or("none".into(), |AsyncResource { status, input, value }| {
        let status = format!("{status:?}").to_lowercase();
        format!("{status} {input} {}", value.unwrap_or("-".into()))
    });
    jsx! { <p id="loaded">{text}</p> }
}

#[component]
pub fn HooksPage() -> Node {
    let scope = use_ref(|| None::<HtmlElement>);
    let text = use_value("cut", "short".to_owned(), str::to_owned);
    use_memo((), || {
        connect_focus_blockers(FocusBlockers {
            has_modal_open: Rc::new(|| MODAL.get()),
            has_popouts_open: Rc::new(|| false),
            is_media_viewer_open: Rc::new(|| false),
            is_quick_switcher_open: Rc::new(|| SWITCHER.get()),
        });
        set_context_menu_target(|| menu_target().get().map(Into::into));
    });
    action("modal", |x| MODAL.set(yes(x)));
    action("switcher", |x| SWITCHER.set(yes(x)));
    use_effect((), || {
        Listener::new(&dom::window(), "cmd", |e: web::CustomEvent| {
            let detail = e.detail().as_string().unwrap_or_default();
            let (name, argument) = detail.split_once(' ').unwrap_or((&detail, ""));
            let run = ACTIONS.with_borrow(|all| all.iter().find(|(known, _)| *known == name).map(|(_, run)| run.clone()));
            if let Some(run) = run {
                view::flush_sync(|| run(argument));
            }
        })
    });
    jsx! {
        <main>
            <Fields /><Roving /><button id="outside" type="button">"outside"</button>
            <div ref={scope}>
                <button id="inside" type="button">"inside"</button>
                {LAYOUT_HOLD_SCOPE.provide(Some(scope.into()), jsx! { <Held /> })}
            </div>
            <Cut id="one" text={&text} /><Cut id="two" text={&text} vertical={true} /><Cut id="three" text={&text} range={true} />
            <Deferred /><Anchored /><List /><Loaded />
        </main>
    }
}
