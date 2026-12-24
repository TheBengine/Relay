// SPDX-License-Identifier: AGPL-3.0-or-later

//! The same pages as `oracle/placing.tsx`.

#[path = "popouts.rs"]
mod popouts;

use crate::log;
use ui_base::floating::*;
use ui_base::state::{above, keyboard_mode};
use ui_base::tooltip::*;
use view::prelude::*;
use wasm_bindgen::prelude::*;

rx::store!(fn menu_open() -> Obs<bool> = Obs::new(false););

#[wasm_bindgen]
pub fn set_keyboard_mode(on: bool) {
    rx::batch(|| if on { keyboard_mode().enter(false) } else { keyboard_mode().exit() });
}
#[wasm_bindgen]
pub fn set_menu_open(on: bool) {
    above::set_context_menu_open(|_| menu_open().get());
    menu_open().set(on);
}

pub fn page(name: &str) -> Option<Node> {
    set_keyboard_mode(false);
    Some(match name {
        "tooltips" => jsx!(<Tooltips />),
        "popouts" => jsx!(<popouts::PopoutPage />),
        "dialogs" => jsx!(<Dialogs />),
        "hovers" => jsx!(<Hovers />),
        _ => return None,
    })
}

pub fn at(left: i32, top: i32) -> Style {
    style! { "position" => "absolute", "left" => px(left), "top" => px(top), "width" => px(60), "height" => px(30) }
}

#[component]
fn Plain(name: Str) -> Node {
    jsx!(<b>{name}</b>)
}

#[component]
fn Tooltips() -> Node {
    let text = use_state(|| "Short");
    let disabled = use_state(|| false);
    jsx! {
        <div style={style! { "height" => px(300), "overflow" => "auto" }} id="scroller">
            <div style={style! { "height" => px(900) }}>
                <Tooltip text={text.get()}>
                    <button type="button" id="a" style={at(300, 100)} aria-describedby="other" onClick={|| log("click")}
                        onMouseEnter={|| log("enter")} onFocus={|| log("focus")} disabled={disabled.get()}>"A"</button>
                </Tooltip>
                <Tooltip text="Beside" position={TooltipPosition::Right} delay={250} size={TooltipSize::Large}
                    kind={TooltipKind::Error} maxWidth={TooltipMaxWidth::Xl}>
                    <button type="button" id="b" style={at(400, 100)}><i aria-hidden="true">"x"</i></button>
                </Tooltip>
                <Tooltip text={|| jsx!(<em>"made"</em>)} position={TooltipPosition::Bottom} nudge={4.0} padding={2.0}
                    maxWidth={TooltipMaxWidth::None} ariaHidden={true}>
                    <b id="c" style={at(200, 100)}>"C"</b>
                </Tooltip>
                <Tooltip text="Not for every component"><Plain name="wrapped" /></Tooltip>
                <Tooltip text="At the edge, where it finds no room above">
                    <a id="d" href="#d" style={at(0, 0)}>"D"</a>
                </Tooltip>
                <Tooltip text="  "><button type="button" id="e" style={at(500, 100)}>"E"</button></Tooltip>
                <button type="button" id="longer" onClick={move || text.set("A much longer text than before")} />
                <button type="button" id="disable" onClick={move || disabled.toggle()} />
            </div>
        </div>
    }
}

#[component]
fn Hovers() -> Node {
    let tooltip = use_hover_floating_tooltip(200, Placement::RIGHT);
    jsx! {
        <div style={style! { "height" => px(300) }}>
            <HoverFloatingTooltipTrigger tooltip={&tooltip}>
                <button type="button" id="a" style={at(300, 100)}>"A"</button>
            </HoverFloatingTooltipTrigger>
            <HoverFloatingTooltipSurface tooltip={&tooltip} className="mine" data-flx="a.b">
                <div id="inside" style={style! { "width" => px(80), "height" => px(90) }} />
            </HoverFloatingTooltipSurface>
            <p>{if tooltip.is_open { "open" } else { "closed" }}</p>
        </div>
    }
}

#[component]
fn Dialog(id: Str, inert: bool, empty: bool, #[default(true)] returns: bool) -> Node {
    let open = use_state(|| false);
    let floating = use_floating(FloatingOptions {
        open: Some(open.get()),
        on_open_change: Some(Callback::new(with!((id) move |change: OpenChange| {
            let reason = match change.reason {
                Reason::Click => "click",
                Reason::EscapeKey => "escape-key",
                Reason::OutsidePress => "outside-press",
                _ => "undefined",
            };
            log(format!("{id} {} {reason}", change.open));
            open.set(change.open);
        }))),
        placement: Placement::BOTTOM_START,
        middleware: vec![offset(4), flip(()), shift(8.0)],
        while_mounted: Some(AutoUpdate::default()),
        ..FloatingOptions::default()
    });
    let props = use_interactions([
        use_click(&floating),
        use_dismiss(&floating, Dismiss::default()),
        use_role(&floating, "dialog"),
    ]);
    let second = use_ref(|| None::<web::HtmlButtonElement>);
    let inside = use_callback((), |()| dom::document().get_element_by_id("kept").into_iter().collect::<Vec<_>>());
    jsx! {
        <>
            <button type="button" id={&id} ref={&floating.set_reference} {..props.reference(Attrs::new())}>{&id}</button>
            {open.get().then(|| jsx! {
                <FloatingPortal>
                    <FloatingOverlay lockScroll={inert} className="over" style={style! { "z-index" => 3 }}>
                        <FloatingFocusManager context={&floating} visuallyHiddenDismiss={inert} outsideElementsInert={inert}
                            returnFocus={ReturnFocus::from(returns)} getInsideElements={inside}
                            initialFocus={if inert { second.into() } else { InitialFocus::Tabbable(0) }}>
                            <div ref={&floating.set_floating} id={format!("{id}-content")} style={floating.styles()}
                                {..props.floating(Attrs::new())}>
                                {(!empty).then(|| jsx! {
                                    <>
                                        <input id={format!("{id}-1")} />
                                        <button type="button" id={format!("{id}-2")} ref={second} onClick={move || open.set(false)} />
                                        <button type="button" disabled={true} />
                                        <input type="radio" name="r" id={format!("{id}-3")} defaultChecked={true} />
                                        <input type="radio" name="r" />
                                        <Dialog id={format!("{id}-in")} />
                                    </>
                                })}
                            </div>
                        </FloatingFocusManager>
                    </FloatingOverlay>
                </FloatingPortal>
            })}
        </>
    }
}

#[component]
fn Dialogs() -> Node {
    jsx! {
        <div style={style! { "height" => px(1500) }}>
            <p id="kept"><button type="button" id="outside" onClick={|| log("outside")}>"out"</button></p>
            <p aria-live="polite" />
            <p aria-hidden="true" />
            <Dialog id="x" />
            <Dialog id="y" inert={true} />
            <Dialog id="z" empty={true} returns={false} />
            <Tooltip text={|| jsx!(<button type="button">"inside of a portal"</button>)}><button type="button" id="tip" /></Tooltip>
        </div>
    }
}
