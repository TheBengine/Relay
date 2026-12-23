// SPDX-License-Identifier: AGPL-3.0-or-later

//! The same pages as `oracle/placing.tsx`.

use crate::log;
use ui_base::floating::Placement;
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
    Some(match name {
        "tooltips" => jsx!(<Tooltips />),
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
