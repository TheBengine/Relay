// SPDX-License-Identifier: AGPL-3.0-or-later

//! Small components that `run.mjs` drives in a real browser to check that
//! `view` behaves like React. One per behaviour.

mod pages;

use std::cell::RefCell;
use view::prelude::*;
use wasm_bindgen::prelude::*;

thread_local! { static LOG: RefCell<Vec<String>> = RefCell::default(); }
fn log(text: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(text.into()));
}
#[wasm_bindgen]
pub fn take_log() -> String {
    LOG.with(|log| log.take()).join(" ")
}

#[component]
fn Counter() -> Node {
    let count = use_state(|| 0);
    let label = if count.get() == 1 { "time" } else { "times" };
    jsx! {
        <button id="count" className={cx!["base", (count.get() > 1, "many")]} disabled={count.get() >= 3}
            onClick={move |_: MouseEvent| { count.update(|n| *n += 1); count.update(|n| *n += 0); }}>
            "Clicked " {count.get()} " " {label}
        </button>
    }
}

#[component]
fn Row(id: Str, on_gone: Option<Callback<Str>>) -> Node {
    let clicks = use_state(|| 0);
    use_effect((), with!((id) move || { log(format!("+{id}")); move || log(format!("-{id}")) }));
    jsx! { <li data-id={&id} onClick={move |_: MouseEvent| clicks.update(|n| *n += 1)}>{&id} ":" {clicks.get()}<input /></li> }
}

/// Keyed children keep their state and their DOM node when they move.
#[component]
fn List() -> Node {
    let order = use_state(|| "abc".to_string());
    use_layout_effect((), move || { SET_ORDER.with(|set| *set.borrow_mut() = Some(order)); });
    let rows: Vec<Node> = order.get().chars().map(|id| jsx! { <Row key={id} id={id.to_string()} /> }).collect();
    jsx! { <ul>{(!rows.is_empty()).then(|| jsx!(<b>"first"</b>))}{rows}<i>"last"</i></ul> }
}
thread_local! { static SET_ORDER: RefCell<Option<State<String>>> = const { RefCell::new(None) }; }
/// Not allowed: a hook that is only called sometimes. A debug build says so.
#[component]
fn Unsteady() -> Node {
    let clicks = use_state(|| 0);
    if clicks.get() == 1 {
        return jsx! { <button id="unsteady" onClick={move |_: MouseEvent| clicks.set(2)}>"early"</button> };
    }
    let last = use_ref(|| 7);
    jsx! { <button id="unsteady" onClick={move |_: MouseEvent| clicks.set(1)}>{last.get()}</button> }
}

#[wasm_bindgen]
pub fn set_order(order: String) {
    SET_ORDER.with(|set| set.borrow().unwrap()).set(order);
}

#[component]
fn Child(name: Str) -> Node {
    use_layout_effect((), with!((name) move || { log(format!("layout:{name}")); move || log(format!("unlayout:{name}")) }));
    use_effect((), with!((name) move || { log(format!("effect:{name}")); move || log(format!("uneffect:{name}")) }));
    let node = use_ref(|| None::<HtmlElement>);
    use_layout_effect((), move || log(if node.get().is_some() { "ref" } else { "noref" }));
    jsx! { <p ref={node}>{name}</p> }
}
#[component]
fn Effects() -> Node {
    let shown = use_state(|| true);
    use_layout_effect(shown.get(), || log("layout:parent"));
    use_insertion_effect(shown.get(), || log("insertion:parent"));
    use_effect(shown.get(), || log("effect:parent"));
    // A function as `ref` measures the element: it is called when it stands on the page.
    let ruler = use_callback((), |element: Option<web::Element>| {
        log(element.map_or("off".into(), |element| format!("height:{}", element.client_height())));
    });
    jsx! { <div><button id="hide" onClick={move |_: MouseEvent| shown.toggle()}>"x"</button>
        {shown.get().then(|| jsx! { <><Child name="a"/><Child name="b"/></> })}
        {shown.get().then(|| jsx! { <p ref={ruler} style={style! { "height" => "9px" }}/> })}</div> }
}

static DEPTH: Context<i32> = Context::new(|| 0);
#[component]
fn Inner() -> Node {
    let depth = use_context(&DEPTH);
    jsx! { <div id="inner" onClick={move |e: MouseEvent| { log("inner"); if depth > 6 { e.stop_propagation() } }}>{depth}</div> }
}
#[component]
fn Middle(children: Node) -> Node { log("middle"); children }
/// Context and events go through a portal as through the tree, not the page.
#[component]
fn Portals() -> Node {
    let depth = use_state(|| 5);
    jsx! {
        <section id="owner" onClickCapture={|_: MouseEvent| log("capture")} onClick={move |_: MouseEvent| { log("owner"); depth.update(|d| *d += 1) }}
            onMouseEnter={|_: MouseEvent| log("enter")} onMouseLeave={|_: MouseEvent| log("leave")}>
            {DEPTH.provide(depth.get(), portal(jsx! { <Middle><Inner/></Middle> }, &dom::body()))}
        </section>
    }
}

#[component]
fn Bare() -> Node {
    jsx! { <b id="bare">"x"</b> }
}
/// What a component draws through a portal belongs to the portal's place, not to the element around it.
#[component]
fn Inside() -> Node {
    let place = use_state(|| None::<web::Element>);
    let found = use_ref(|| None::<web::Element>);
    use_layout_effect((), move || place.set(found.get()));
    jsx! {
        <section onClick={|_: MouseEvent| log("tree")}>
            <div onClick={|_: MouseEvent| log("page")}><i ref={found} /></div>
            {place.get().map(|place| portal(jsx! { <Bare/> }, &place))}
        </section>
    }
}

/// An input shows its state, not what was typed.
#[component]
fn Inputs() -> Node {
    let text = use_state(|| "ab".to_string());
    let on = use_state(|| false);
    let pick = use_state(|| "two".to_string());
    jsx! {
        <div onClickCapture={|_: MouseEvent| {}} onChangeCapture={|_: AnyEvent| log("before")}>
            <input id="digits" value={text.get()} onChange={move |e: AnyEvent| { log("change"); text.set(e.value().chars().filter(|c| !c.is_ascii_digit()).collect()) }} />
            <input id="stuck" type="checkbox" checked={false} onChange={move |_: AnyEvent| log("tick")} />
            <input id="box" type="checkbox" checked={on.get()} onClick={|e: MouseEvent| e.stop_propagation()} onChange={move |e: AnyEvent| on.set(e.checked())} />
            <input id="round" type="radio" checked={true} onChange={|_: AnyEvent| log("again")} />
            <textarea id="area" value={text.get()} />
            <select id="pick" value={pick.get()} onChange={move |e: AnyEvent| pick.set(e.value())}><option value="one">"1"</option><option value="two">"2"</option></select>
            <input id="focus" autoFocus onFocus={|_: FocusEvent| log("focus")} onBlur={|_: FocusEvent| log("blur")} />
            <output>{text.get()} "|" {on.get().to_string()} "|" {pick.get()}</output>
        </div>
    }
}

thread_local! { static STORE: Obs<i32> = Obs::new(1); }
fn store<R>(f: impl FnOnce(&Obs<i32>) -> R) -> R { STORE.with(f) }
#[component]
fn Even() -> Node {
    let even = use_computed((), || store(|n| n.get()) % 2 == 0);
    log("even");
    jsx! { <em>{if even { "even" } else { "odd" }}</em> }
}
/// Reads a store that a child changes while the page is first made.
#[component]
fn First() -> Node {
    let node = use_ref(|| None::<HtmlElement>);
    use_effect((), move || log(if node.get().is_some() { "ref" } else { "noref" }));
    let n = store(Obs::get);
    jsx! { <p ref={node}>{n}<Changes /></p> }
}
#[component]
fn Changes() -> Node {
    use_memo((), || store(|n| n.update(|n| *n += 1)));
    Node::Empty
}
#[component]
fn Store() -> Node {
    log("store");
    jsx! { <div id="store" onClick={|_: MouseEvent| store(|n| n.update(|n| *n += 1))} onDoubleClick={|_: MouseEvent| store(|n| n.update(|n| *n += 2))}>{store(|n| n.get())}<Even/></div> }
}

#[component]
fn Button(#[rest] rest: Attrs, children: Node, #[default("button")] kind: Str, #[default(3)] size: u32) -> Node {
    jsx! { <button type={kind} data-size={size} {..rest}>{children}</button> }
}
/// Attributes, handlers and refs that a wrapper adds reach the element.
#[component]
fn Cloned() -> Node {
    let (a, b) = (use_ref(|| None::<HtmlElement>), use_ref(|| None::<HtmlElement>));
    use_layout_effect((), move || log(format!("{}", a.get().is_some() && a.get() == b.get())));
    let child = jsx! { <Button data-flx="own" ref={a} aria-label="old">"hi"</Button> };
    child.with_attrs(Attrs::new().set("aria-label", "new").set("id", "cloned").refer(b).on("click", || log("clone")))
}

/// What stands later wins, also on a component.
#[component]
fn Order() -> Node {
    let rest = Attrs::new().set("title", "rest").set("lang", "rest").set("aria-busy", "rest").set("data-size", 9);
    jsx! { <Button title="own" aria-busy="own" {..rest} lang="own" data-size={4}>"o"</Button> }
}

#[component]
fn Svg() -> Node {
    jsx! { <svg viewBox="0 0 8 8" strokeWidth={2} style={style! { "--a" => "1", "width" => px(8), "height" => None::<Str> }}><path d="M0 0h8" fillRule="evenodd"/><foreignObject><div>"html"</div></foreignObject></svg> }
}

/// `n` rows of the size of a message, to time against React.
#[component]
fn Many(n: usize) -> Node {
    let from = use_state(|| 0);
    let rows: Vec<Node> = (0..n).map(|i| { let i = i + from.get(); jsx! {
        <article key={i} class="row" data-n={i}><div class="avatar"><img alt="" draggable={false}/></div><div class="body"><h3><span class="name">"Name " {i}</span><time>"12:00"</time></h3><p>"Some text for message " {i}</p></div></article> } }).collect();
    jsx! { <div id="many" onClick={move |_: MouseEvent| from.update(|f| *f += 1000)}>{rows}</div> }
}

/// A wrapper's handlers run besides those the child has, also when the child is a component with its own props.
#[component]
fn Pressed(on_click: Option<Callback>, disabled: bool, children: Node, #[rest] rest: Attrs) -> Node {
    jsx! { <button id="pressed" onClick={on_click} {..rest}>{children}</button> }
}
#[component]
fn Plain() -> Node {
    jsx! { <i /> }
}
#[component]
fn Wrap(children: Node) -> Node {
    let child = children.only();
    log(format!("{}{}{}", child.is_disabled(), child.takes_attrs(), child.children().to_vec().len()));
    child.with_attrs(Attrs::new().also_on("click", || log("added")).also_on_capture("click", || log("inwards")))
}
#[component]
fn Wrapped() -> Node {
    jsx! {
        <Wrap><Wrap><Pressed onClick={|| log("own")} disabled={true}>"a" "b"</Pressed></Wrap></Wrap>
        <Wrap><b id="pressed-too" onClick={|e: MouseEvent| { e.stop_propagation(); log("own") }} aria-disabled="true">"c"</b></Wrap>
        <Wrap><Plain /></Wrap>
    }
}

#[wasm_bindgen]
pub fn show(name: &str, element: web::Element) {
    let node = match name {
        "counter" => jsx!(<Counter/>),
        "list" => jsx!(<List/>),
        "effects" => jsx!(<Effects/>),
        "portals" => jsx!(<Portals/>),
        "inside" => jsx!(<Inside/>),
        "inputs" => jsx!(<Inputs/>),
        "first" => jsx!(<First/>),
        "store" => jsx!(<Store/>),
        "cloned" => jsx!(<Cloned/>),
        "order" => jsx!(<Order/>),
        "wrapped" => jsx!(<Wrapped/>),
        "svg" => jsx!(<Svg/>),
        "pages" => jsx!(<pages::Pages/>),
        "unsteady" => jsx!(<Unsteady/>),
        "many" => jsx!(<Many n={1000usize}/>),
        _ => panic!("no such test"),
    };
    let root = view::Root::new(&element);
    root.render(node);
    ROOT.with(|kept| kept.borrow_mut().push(root));
}
thread_local! { static ROOT: RefCell<Vec<view::Root>> = RefCell::default(); }
#[wasm_bindgen]
pub fn clear() {
    ROOT.with(|kept| kept.take()).into_iter().for_each(view::Root::unmount);
}
