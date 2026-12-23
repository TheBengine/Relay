// SPDX-License-Identifier: AGPL-3.0-or-later

use super::at;
use crate::log;
use ui_base::floating::Placement;
use ui_base::popover::*;
use ui_base::state::{layer_manager, popouts, LayerType};
use ui_base::tooltip::TooltipPosition;
use view::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn init() {
    layer_manager().init();
    ui_base::overlay::dismiss_guard::install();
}
#[wasm_bindgen]
pub fn close_popouts() {
    popouts().close_all();
}
#[wasm_bindgen]
pub fn popout_facts() -> String {
    let all = popouts();
    let facts = [
        all.is_open("a"),
        all.has_dependents("a"),
        all.is_dependent_on(&"a-sub".into(), "a"),
        all.requires_backdrop(&dom::document()),
        layer_manager().is_top_layer(LayerType::Popout, &"a".into()),
    ];
    facts.map(|fact| fact.to_string()).join(" ")
}

#[component]
fn Menu(name: Str, on_close: Callback) -> Node {
    let resizing = use_popout_resize_position_controller();
    let session = use_ref(|| None::<PopoutResizePositionSession>);
    let deep = with!((name) move |_: PopoutRender| jsx! {
        <i style={style! { "display" => "block", "width" => px(50), "height" => px(50) }} id={format!("{name}-deep")} />
    });
    let drag = move || {
        session.set(Some(resizing.begin.run()));
        if let Some(session) = session.get() {
            session.update_offset.call(PopoutResizePositionOffset { x: -20.0, y: 15.0 });
        }
    };
    let drop = move || {
        if let Some(session) = session.get() {
            session.finish.call(PopoutResizePositionOffset { x: -2000.0, y: 25.0 });
        }
    };
    jsx! {
        <div role="menu" id={format!("{name}-menu")} style={style! { "width" => px(150), "height" => px(120) }}>
            <button type="button" role="menuitem" id={format!("{name}-1")} onClick={move || on_close.run()} />
            <button type="button" role="menuitem" disabled={true} />
            <button type="button" role="menuitem" id={format!("{name}-3")} />
            <Popout uniqueId={format!("{name}-sub")} position={Placement::RIGHT_START} render={deep}>
                <button type="button" id={format!("{name}-more")}>"more"</button>
            </Popout>
            <button type="button" id={format!("{name}-drag")} onClick={drag} />
            <button type="button" id={format!("{name}-drop")} onClick={drop} />
        </div>
    }
}

#[component]
pub fn PopoutPage() -> Node {
    let there = use_state(|| true);
    let is_open = use_popout("a");
    let told = |text: &'static str| Callback::new(move |()| log(text));
    let may_close = |event: Option<web::Event>| {
        log(format!("may close {}", event.map_or("undefined".into(), |event| event.type_())));
        true
    };
    jsx! {
        <div style={style! { "height" => px(1500) }}>
            <p>{if is_open { "a is open" } else { "a is closed" }}</p>
            <Popout uniqueId="a" position={Placement::BOTTOM_START} onOpen={told("a opens")} onClose={told("a closes")}
                tooltip="What a does" tooltipPosition={TooltipPosition::Left}
                render={|popout: PopoutRender| jsx!(<Menu name="a" onClose={popout.on_close} />)}>
                <button type="button" id="a" style={at(300, 100)} aria-haspopup="menu" onClick={|| log("click")}
                    onKeyDown={|e: KeyboardEvent| log(e.key())}><b>"a"</b></button>
            </Popout>
            <Popout uniqueId="b" position={Placement::TOP} animationType={PopoutAnimation::None} disableBackdrop={true}
                onOpen={told("b opens")} onClose={told("b closes")} onCloseRequest={may_close}
                render={|_: PopoutRender| jsx!(<input id="b-in" />)}>
                <div id="b" tabIndex={0} style={at(400, 100)}>"words"</div>
            </Popout>
            <Popout uniqueId="c" position={Placement::RIGHT_START} animationType={PopoutAnimation::ProfileSlide} hoverDelay={100}
                zIndexBoost={5} containerClass="mine" onOpen={told("c opens")} onClose={told("c closes")}
                render={|_: PopoutRender| jsx!(<div id="c-in" style={style! { "width" => px(100), "height" => px(60) }} />)}>
                <button type="button" id="c" style={at(500, 100)} />
            </Popout>
            {there.get().then(|| jsx! {
                <Popout uniqueId="d" position={Placement::LEFT} freezePosition={true} constrainHeight={false}
                    shouldOpenOnClick={|e: MouseEvent| !e.shift_key()} onOpen={told("d opens")} onClose={told("d closes")}
                    render={|_: PopoutRender| jsx!(<p id="d-in">"text only"</p>)}>
                    <button type="button" id="d" style={at(600, 400)} />
                </Popout>
            })}
            <button type="button" id="gone" onClick={move || there.set(false)} />
            <Popouts />
        </div>
    }
}
