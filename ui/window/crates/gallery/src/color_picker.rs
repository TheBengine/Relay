// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use ui::color_picker::{ColorPickerField, ColorPickerPopover};
use view::prelude::*;

const NAMED: [&str; 16] = [
    "#FF0000", "#FF8000", "#FFFF00", "#00FF00", "#00FFFF", "#0000FF", "#8000FF", "#FF00FF", "#FFFFFF", "#000000", "#808080", "#5C4033",
    "#FFC0CB", "#808000", "#203040", "#ff0080",
];

pub const SCENES: &[Scene] = &[
    ("color-picker/states", states),
    ("color-picker/typing", kept_and_other),
    ("color-picker/open", kept_and_other),
    ("color-picker/pressing", kept_and_other),
    ("color-picker/closing", kept_and_other),
    ("color-picker/keys", kept_and_other),
    ("color-picker/drag", || narrow(jsx!(<Kept label="Colour" />))),
    ("color-picker/reset", || narrow(jsx!(<Kept label="Colour" />))),
    ("color-picker/reset to default", reset_to_default),
    ("color-picker/bottom", || fixed(style! { "top" => px(520), "left" => px(100), "width" => px(320) })),
    ("color-picker/right edge", || fixed(style! { "top" => px(20), "right" => px(0), "width" => px(120) })),
    ("color-picker/no room", || fixed(style! { "top" => px(240), "left" => px(100), "width" => px(320) })),
    ("color-picker/disabled", || narrow(jsx!(<><Kept label="Colour" disabled /><Other /></>))),
    ("color-picker/refuses", refuses),
    ("color-picker/changes", changes),
    ("color-picker/popover", || jsx!(<Picker />)),
    ("color-picker/popover alpha", || jsx!(<Picker showAlpha start="#3366CC80"><b>"Between"</b></Picker>)),
    ("color-picker/popover plain", || jsx!(<Picker start="#4641D9" />)),
    ("color-picker/popover odd", || jsx!(<Picker start="not a colour" />)),
    ("color-picker/popover alpha keys", || jsx!(<Picker showAlpha start="#3366CC80" />)),
    ("color-picker/names", names),
];

fn narrow(children: Node) -> Node {
    jsx!(<div style={style! { "width" => px(320) }}>{children}</div>)
}
fn fixed(style: Style) -> Node {
    jsx!(<div style={style.with("position", "fixed")}><Kept /></div>)
}
fn log_change(value: u32) {
    log(format!("change {value}"));
}
#[component]
fn Other() -> Node {
    jsx!(<button id="other" type="button">"Other"</button>)
}
/// A field that keeps the colour it is given and says so.
#[component]
fn Kept(label: Option<Str>, disabled: bool) -> Node {
    let value = use_state(|| 0x3366cc);
    let change = move |new: u32| {
        log_change(new);
        value.set(new);
    };
    jsx!(<ColorPickerField label={label} disabled={disabled} value={value.get()} onChange={change} />)
}
#[component]
fn Picker(#[default("#3366CC")] start: Str, show_alpha: bool, children: Node) -> Node {
    let color = use_state(|| start);
    let change = move |new: Str| {
        log(format!("change {new}"));
        color.set(new);
    };
    let reset = move || {
        log("reset");
        color.set("#4641D9".into());
    };
    jsx!(<ColorPickerPopover color={color.get()} onChange={change} onReset={reset} showAlpha={show_alpha}>{children}</ColorPickerPopover>)
}

fn kept_and_other() -> Node {
    narrow(jsx!(<><Kept label="Colour" /><Other /></>))
}
fn states() -> Node {
    let none = |_: u32| {};
    jsx! {
        <div style={style! { "width" => px(320), "display" => "flex", "flex-direction" => "column", "gap" => px(8) }}>
            <ColorPickerField label="Colour" description="Of the name" value={0x3366cc} onChange={none} />
            <ColorPickerField label="Off" value={0xffcc00} onChange={none} disabled />
            <ColorPickerField value={0} onChange={none} className="mine" descriptionClassName="theirs" />
            <ColorPickerField value={0} defaultValue={0x99aab5} isDefaultValue onChange={none} description="" />
            <ColorPickerField value={0} defaultValue={0x99aab5} onChange={none} />
            <ColorPickerField value={0xffffff} onChange={none} />
        </div>
    }
}
fn reset_to_default() -> Node {
    let value = use_state(|| 0x3366cc);
    let reset = move || {
        log("reset");
        value.set(0);
    };
    let change = move |new: u32| {
        log_change(new);
        value.set(new);
    };
    narrow(jsx!(<ColorPickerField value={value.get()} defaultValue={0x99aab5} isDefaultValue={value.get() == 0} onReset={reset} onChange={change} />))
}
fn refuses() -> Node {
    narrow(jsx!(<><ColorPickerField value={0x3366cc} onChange={log_change} /><Other /></>))
}
fn changes() -> Node {
    let value = use_state(|| 0x3366cc);
    narrow(jsx! {
        <>
            <ColorPickerField value={value.get()} onChange={|_: u32| {}} />
            <button id="other" type="button" onClick={move || value.update(|value| *value += 0x2200)}>"Other"</button>
        </>
    })
}
fn names() -> Node {
    let picker = |color: &&'static str| jsx!(<ColorPickerPopover key={*color} color={*color} onChange={|_: Str| {}} onReset={|| {}} />);
    jsx!(<div style={style! { "display" => "flex", "flex-wrap" => "wrap" }}>{NAMED.iter().map(picker).collect::<Vec<_>>()}</div>)
}
