// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use icons::{MagnifyingGlassIcon, PlusIcon, XIcon};
use ui::character_counter::{CharacterCountAnnouncer, CharacterCounter};
use ui::components::form::{Input, RenderInputArgs, Switch, Textarea};
use view::prelude::*;
use view::web::HtmlInputElement;

pub const SCENES: &[Scene] = &[
    ("forms/input-shapes", input_shapes),
    ("forms/input-controlled", input_controlled),
    ("forms/input-render", input_render),
    ("forms/textarea-shapes", textarea_shapes),
    ("forms/textarea-grows", textarea_grows),
    ("forms/textarea-measured", textarea_measured),
    ("forms/counter", counter),
    ("forms/switch-shapes", switch_shapes),
    ("forms/switch-use", switch_use),
    ("forms/switch-in-form", switch_in_form),
];

fn input_shapes() -> Node {
    jsx! { <>
        <Input label="Name" placeholder="Ada" defaultValue="A" required maxLength={12} minLength={2} data-flx="own" className="mine" />
        <Input placeholder="Search" leftIcon={jsx!(<MagnifyingGlassIcon size={16} weight="bold" />)} />
        <Input placeholder="  " rightIcon={jsx!(<XIcon size={16} />)} aria-describedby="hint" />
        <Input aria-label="Named" placeholder="Not the name" leftElement={jsx!(<button type="button">"A"</button>)} leftIcon={jsx!(<PlusIcon />)} rightElement={jsx!(<button type="button">"B"</button>)} />
        <Input id="own-id" label="Wrong" labelRight={jsx!(<i>"right"</i>)} error="That is wrong" footer={jsx!(<p>"Footer"</p>)} aria-describedby="more" value="abc" />
        <Input error="Without a label" footer="Below" value="" onChange={|| {}} />
        <Input type="email" autoComplete="email" label="Mail" disabled value="a@b.c" readOnly={false} />
        <Input type="number" value="1.50" min={0} max={9} step={0.5} onChange={|| {}} error="" />
        <Input autoComplete="new-password" type="password" placeholder="•••" label={jsx!(<b>"Secret"</b>)} />
    </> }
}

fn input_controlled() -> Node {
    let text = use_state(|| "ab".to_string());
    let node = use_ref(|| None::<HtmlInputElement>);
    let error = (text.get().len() > 4).then_some("Too long");
    jsx! { <>
        <Input id="a" ref={node} autoFocus value={text.get()} error={error.map(Str::from)}
            onChange={move |e: AnyEvent| { log(format!("change {}", e.value())); text.set(e.value().chars().filter(|c| !c.is_ascii_digit()).collect()) }}
            onFocus={|| log("focus")} onBlur={|| log("blur")} onKeyDown={|e: KeyboardEvent| log(format!("key {}", e.key()))} label="Letters" />
        <Input id="b" value={text.get()} />
        <Input id="c" type="password" value={text.get()} onChange={move |e: AnyEvent| { log(format!("secret {}", e.value())); text.set(e.value()) }} label="Secret" />
        <Input id="d" sensitive value={text.get()} onChange={|e: AnyEvent| log(format!("kept {}", e.value()))} />
        <Input id="e" autoComplete="one-time-code" value={text.get()} onChange={move |e: AnyEvent| text.set(e.value().to_uppercase())} />
        <button id="f" type="button" onClick={move || { text.set("set".into()); if let Some(node) = node.get() { node.select() } }}>"Set"</button>
    </> }
}

fn input_render() -> Node {
    let text = use_state(String::new);
    let is_empty = text.with(String::is_empty);
    let render = move |args: RenderInputArgs| {
        if is_empty {
            args.default_input
        } else {
            jsx!(<div className={args.input_class_name}><input {..args.input_props} size={4} /></div>)
        }
    };
    jsx! { <Input label="Own" value={text.get()} onChange={move |e: AnyEvent| text.set(e.value())} placeholder="P" leftIcon={jsx!(<PlusIcon />)} renderInput={render} /> }
}

fn textarea_shapes() -> Node {
    jsx! { <>
        <Textarea label="About" placeholder="Write" />
        <Textarea label="Long" value={"one\ntwo\nthree\nfour\nfive"} onChange={|| {}} minRows={1.0} maxRows={3.0} showCharacterCount maxLength={1000u32} className="dropped" style={style! { "color" => "red" }} />
        <Textarea label="" placeholder="No label" error="Wrong" footer={jsx!(<p>"Footer"</p>)} rows={3u32} id="ta" aria-describedby="more" />
        <Textarea label="Off" disabled value="off" actionButton={jsx!(<button type="button">"Act"</button>)} showCharacterCount maxLength={5u32} data-flx="own" />
    </> }
}

fn textarea_grows() -> Node {
    let text = use_state(|| "ab".to_string());
    jsx! { <>
        <Textarea id="t" label="Grows" value={text.get()} onChange={move |e: AnyEvent| { log(format!("change {}", e.value())); text.set(e.value()) }}
            minRows={1.0} maxRows={4.0} maxLength={60u32} showCharacterCount onPaste={|| log("paste")} />
        <Textarea id="u" label="Free" defaultValue="free" onChange={|e: AnyEvent| log(format!("free {}", e.value()))} minRows={2.0} />
        <button id="f" type="button" onClick={move || text.set("x\ny\nz".into())}>"Set"</button>
    </> }
}

fn textarea_measured() -> Node {
    use_state(|| view::js_sys::Function::new_no_args("CSS.supports = () => false").call0(&JsValue::NULL).is_ok());
    textarea_grows()
}

fn counter() -> Node {
    let n = use_state(|| 40i64);
    jsx! { <>
        <CharacterCounter currentLength={n.get()} maxLength={100i64} className="mine" />
        <CharacterCounter currentLength={n.get()} maxLength={5000i64} />
        <CharacterCountAnnouncer currentLength={n.get()} maxLength={0i64} />
        <button id="a" type="button" onClick={move || n.set(match n.get() { 40 => 60, 60 => 99, _ => 1130 })}>"More"</button>
    </> }
}

fn switch_shapes() -> Node {
    jsx! { <>
        <Switch label="On" value onChange={|_: bool| {}} />
        <Switch label="Off" description="What it does" value={false} onChange={|_: bool| {}} className="mine" compact />
        <Switch label={jsx!(<b>"Never"</b>)} description={jsx!(<i>"why"</i>)} value disabled onChange={|_: bool| {}} ariaDescribedBy="more" id="own" />
        <Switch value={false} onChange={|_: bool| {}} ariaLabel="Named" label=" " />
        <Switch value={false} disabled onChange={|_: bool| {}} ariaLabelledBy="other" ariaLabel="Unused" ariaDescribedBy="more" />
    </> }
}

fn switch_use() -> Node {
    let (a, b) = (use_state(|| false), use_state(|| true));
    jsx! {
        <div onClick={|| log("outside")}>
            <Switch id="a" label="First" description="Text" value={a.get()} onChange={move |v: bool| { log(format!("first {v}")); a.set(v) }} />
            <Switch id="b" label="Stays" value={b.get()} onChange={|v: bool| log(format!("stays {v}"))} />
            <Switch id="c" label="Never" value={b.get()} disabled onChange={|v: bool| log(format!("never {v}"))} />
            <button id="d" type="button" onClick={move || { a.set(true); b.set(false) }}>"Set"</button>
        </div>
    }
}

fn switch_in_form() -> Node {
    let (a, b) = (use_state(|| false), use_state(|| true));
    jsx! {
        <form id="form" onClick={|e: MouseEvent| log(format!("click {}", e.target_element().map_or(String::new(), |t| t.node_name())))}
            onChange={|e: AnyEvent| log(format!("change {}", e.checked()))} onReset={|| log("reset")}>
            <Switch id="a" label="First" value={a.get()} onChange={move |v: bool| { log(format!("first {v}")); a.set(v) }} />
            <Switch id="b" label="Late" value={b.get()} onChange={move |v: bool| { log(format!("late {v}")); view::set_timeout(30, move || b.set(v)) }} />
            <Switch id="c" label="Stays" value={false} onChange={|v: bool| log(format!("stays {v}"))} />
            <Switch id="e" label="Never" value disabled onChange={|v: bool| log(format!("never {v}"))} />
            <button id="d" type="button" onClick={move || a.toggle()}>"Turn"</button>
            <button id="r" type="reset">"Back"</button>
        </form>
    }
}
