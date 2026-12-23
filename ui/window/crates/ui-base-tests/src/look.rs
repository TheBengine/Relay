// SPDX-License-Identifier: AGPL-3.0-or-later

//! Focus rings, settings and theme, beside the present window's own (`oracle/look.tsx`).

use crate::log;
use ui_base::focus_ring::{FocusRing, FocusRingScope, Offset};
use view::prelude::*;

pub fn page(name: &str) -> Option<Node> {
    Some(match name {
        "focus_ring" => jsx! { <Rings /> },
        _ => return None,
    })
}

#[component]
fn Named(#[rest] rest: Attrs) -> Node {
    jsx! { <button type="button" id="named" {..rest}>"named"</button> }
}

#[component]
fn Rings() -> Node {
    let scroller = use_ref(|| None::<HtmlElement>);
    let (input, row, forced) = (use_ref(|| None::<web::HtmlInputElement>), use_ref(|| None::<HtmlElement>), use_ref(|| None::<HtmlElement>));
    let own = use_ref(|| None::<HtmlElement>);
    let (enabled, focused, wide) = (use_state(|| true), use_state(|| None::<bool>), use_state(|| false));
    let ring = |name: &'static str| (move |_: FocusEvent| log(name), move |_: FocusEvent| log(format!("{name}-out")));
    let (focus, blur) = ring("outer");
    let (child_focus, child_blur) = ring("child");
    jsx! {
        <div>
            <button id="enabled" type="button" onClick={move || enabled.toggle()}>"enabled"</button>
            <button id="focused" type="button" onClick={move || focused.set(Some(focused.get() != Some(true)))}>"focused"</button>
            <button id="wide" type="button" onClick={move || wide.toggle()}>"wide"</button>
            <div ref={scroller} style={style! { "position" => "relative", "height" => px(200), "width" => px(400), "overflow" => "auto" }}>
                <FocusRingScope containerRef={scroller}>
                    <FocusRing offset={-2} enabled={enabled.get()} className="extra" focusClassName="has-focus" ringClassName="mine"
                        style={style! { "color" => "red" }} data-flx="outer" {..Attrs::new().on("focusin", focus).on("focusout", blur)}>
                        <button id="a" type="button" ref={own} className="own" onFocus={child_focus} onBlur={child_blur} data-flx="child"
                            style={style! { "border-radius" => "4px 8px", "z-index" => 3, "width" => px(if wide.get() { 200 } else { 100 }) }}>"a"</button>
                    </FocusRing>
                    <FocusRing within={true} offset={Offset { top: 3.0, bottom: -4.0, ..Offset::default() }} focusWithinClassName="within" data-flx="outer-within">
                        <div tabIndex={0} id="b" style={style! { "margin-top" => px(180), "padding" => px(10) }}><input id="c" /></div>
                    </FocusRing>
                    <FocusRing focusTarget={input} ringTarget={row} offset={1.5} focusClassName="never">
                        <label ref={row} style={style! { "display" => "block" }}><input id="d" ref={input} /></label>
                    </FocusRing>
                    <FocusRing focused={focused.get()} ringTarget={forced}><p ref={forced}>"forced"</p></FocusRing>
                    <FocusRing offset={-2} data-flx="on-component"><Named /></FocusRing>
                </FocusRingScope>
            </div>
        </div>
    }
}
