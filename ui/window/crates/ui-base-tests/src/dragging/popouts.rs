// SPDX-License-Identifier: AGPL-3.0-or-later

//! `oracle/dragging_popouts.tsx` has the same pages with the present window's own code.

use super::say;
use ui_base::overlay::use_portal_host;
use ui_base::popout_window::*;
use view::prelude::*;
use view::web::{Document, Element, Window};

static WORD: Context<Str> = Context::new(|| "none".into());

#[component]
fn Inside() -> Node {
    let count = use_state(|| 0);
    let text = use_state(String::new);
    let over = use_state(|| false);
    let word = use_context(&WORD);
    let host = use_portal_host();
    use_effect((), || {
        say("inside".into());
        || say("gone".into())
    });
    let enter = move |is: bool| {
        say(if is { "enter" } else { "leave" }.into());
        over.set(is);
    };
    jsx! {
        <>
            <button type="button" id="inner" onClickCapture={|| say("capture".into())}
                onClick={move || {
                    say("inner".into());
                    count.update(|n| *n += 1);
                }}
                onMouseEnter={move || enter(true)} onMouseLeave={move || enter(false)} onFocus={|| say("focus".into())}
                onBlur={|| say("blur".into())}>{word} " " {count.get()} " " {over.get().to_string()}</button>
            <input id="field" value={text.get()} onChange={move |e: AnyEvent| text.set(e.value().to_uppercase())}
                onKeyDown={|e: KeyboardEvent| say(format!("key {}", e.key()))} />
            <input id="fixed" value="fixed" onChange={|| say("refused".into())} />
            <div id="scrolls" onWheel={|| say("wheel".into())} onScroll={|| say("scroll".into())}
                style={style! { "height" => "40px", "overflow" => "auto" }}>
                <div style={style! { "height" => "400px" }}>"long"</div>
            </div>
            {host.filter(|_| over.get()).map(|host| portal(jsx! { <b id="above">"above"</b> }, &host))}
            {(count.get() > 2).then(|| jsx! {
                <button type="button" id="late" onDoubleClick={|| say("double".into())}
                    onPointerDown={|| say("down".into())}>"late"</button>
            })}
        </>
    }
}

#[component]
fn Popping(restores: bool) -> Node {
    let generation = use_state(|| 0);
    let title = use_state(|| Str::from("First"));
    let pinned = use_state(|| false);
    let restore = Callback::new(move |()| {
        say("restore".into());
        generation.set(0);
    });
    let window = (generation.get() > 0).then(|| jsx! {
        <PopoutWindow windowKey="popped" windowGeneration={generation.get()} title={title.get()} width={420} height={320}
            isAlwaysOnTop={pinned.get()} onToggleAlwaysOnTop={restores.then(|| Callback::new(move |()| pinned.toggle()))}
            onRestore={restores.then_some(restore)}
            onClosed={move |(closed, reason): (u32, PopoutWindowCloseReason)| {
                say(format!("closed {closed} {}", format!("{reason:?}").to_lowercase()));
                generation.set(0);
            }}
            onWindowOpened={|(_, generation): (Window, u32)| say(format!("opened {generation}"))}
            stylesheetExclude={|node: Element| node.id() == "mine"}>
            <Inside />
        </PopoutWindow>
    });
    jsx! {
        <div onClick={|| say("outside".into())} onKeyDown={|| say("key outside".into())}>
            <button type="button" id="open" onClick={move || generation.update(|n| *n += 1)}>"open"</button>
            <button type="button" id="title" onClick={move || title.set("Second".into())}>"title"</button>
            {WORD.provide(title.get(), window)}
        </div>
    }
}

pub fn page(name: &str) -> Option<Node> {
    if !name.starts_with("popout") {
        return None;
    }
    set_layers_of_document(
        |_: &Document| jsx! { <i data-masks="" /> },
        |document: &Document| jsx! { <i data-layers={(*document != dom::document()).to_string()} /> },
        |_: &Document| {
            say("observe".into());
            Cleanup::new(|| say("unobserve".into()))
        },
    );
    Some(jsx! { <Popping restores={name == "popout_titlebar"} /> })
}
