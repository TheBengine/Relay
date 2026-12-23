// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use icons::{MagnifyingGlassIcon, PlusIcon, XIcon};
use ui::character_counter::{CharacterCountAnnouncer, CharacterCounter};
use ui::checkbox::{Checkbox, CheckboxSize, CheckboxType, CheckboxVariant};
use ui::components::form::{
    use_form, use_remote_form_reset, Field, FieldError, Form, Input, RenderInputArgs, RemoteFormReset, Rules, SetValue, Switch, Textarea,
};
use ui::field;
use ui::components::inline_edit::InlineEdit;
use ui::components::slider::{MarkerPosition, ResetButtonPlacement, Slider};
use ui::components::switch_group::{SwitchGroup, SwitchGroupCustomItem, SwitchGroupItem};
use ui::radio_group::{OptionAlign, RadioGroup, RadioOption};
use ui::utils::work;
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
    ("forms/switch-group", switch_group),
    ("forms/checkbox-shapes", checkbox_shapes),
    ("forms/checkbox-use", checkbox_use),
    ("forms/checkbox-in-form", checkbox_in_form),
    ("forms/radio-shapes", radio_shapes),
    ("forms/radio-use", radio_use),
    ("forms/radio-in-form", radio_in_form),
    ("forms/inline-shapes", inline_shapes),
    ("forms/inline-use", inline_use),
    ("forms/form", form),
    ("forms/form-remote", form_remote),
    ("forms/form-textarea", form_textarea),
    ("forms/slider-shapes", slider_shapes),
    ("forms/slider-tooltip", slider_tooltip),
    ("forms/slider-use", slider_use),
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
        <button id="a" type="button" onClick={move || n.set(match n.get() { 40 => 60, 60 => 99, _ => 1130 })}>"More"</button>
        <CharacterCounter currentLength={n.get()} maxLength={100i64} className="mine" />
        <CharacterCounter currentLength={n.get()} maxLength={5000i64} />
        <CharacterCountAnnouncer currentLength={n.get()} maxLength={0i64} />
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

fn switch_group() -> Node {
    let a = use_state(|| false);
    jsx! {
        <SwitchGroup>
            <SwitchGroupItem label="First" value={a.get()} onChange={move |v: bool| { log(format!("first {v}")); a.set(v) }} shortcut={jsx!(<kbd>"K"</kbd>)} />
            <SwitchGroupItem label={jsx!(<b>"Off"</b>)} value disabled onChange={|v: bool| log(format!("off {v}"))} />
            <SwitchGroupCustomItem label="Own" value={a.get()} onChange={move |v: bool| { log(format!("own {v}")); a.set(v) }} extraContent={jsx!(<button id="x" type="button">"Extra"</button>)} />
            <SwitchGroupCustomItem label="Own off" value={!a.get()} disabled onChange={|v: bool| log(format!("own off {v}"))} />
        </SwitchGroup>
    }
}

fn checkbox_shapes() -> Node {
    let (round, menu) = (CheckboxType::Round, CheckboxVariant::Menu);
    jsx! { <>
        <Checkbox>"Plain"</Checkbox>
        <Checkbox checked aria-describedby="more" className="mine">"Ticked"</Checkbox>
        <Checkbox checked type={round} size={CheckboxSize::SMALL} aria-label="Round" />
        <Checkbox size={CheckboxSize(30.0)} aria-label="Large" aria-invalid={true} aria-required={true} noFocus />
        <Checkbox checked variant={menu}><b>"Menu"</b></Checkbox>
        <Checkbox checked variant={menu} disabled>"Menu off"</Checkbox>
        <Checkbox checked disabled>"Off"</Checkbox>
        <Checkbox readOnly>"Read"</Checkbox>
        <Checkbox checked aria-hidden={true} className="mine" />
        <Checkbox disabled variant={menu} type={round} size={CheckboxSize(15.0)} aria-hidden={true} />
        <Checkbox disabled aria-hidden={true} />
    </> }
}

fn checkbox_use() -> Node {
    let (a, b) = (use_state(|| false), use_state(|| true));
    jsx! {
        <div onClick={|| log("outside")}>
            <Checkbox checked={a.get()} onChange={move |v: bool| { log(format!("first {v}")); a.set(v) }} onFocus={|| log("focus")} onBlur={|| log("blur")}>"First"</Checkbox>
            <Checkbox checked={b.get()} onChange={|v: bool| log(format!("stays {v}"))} noFocus onFocus={|| log("never")} onBlur={|| log("blur 2")}>"Stays"</Checkbox>
            <Checkbox checked={b.get()} readOnly onChange={|v: bool| log(format!("read {v}"))} onFocus={|| log("never")}>"Read"</Checkbox>
            <Checkbox checked={b.get()} disabled onChange={|v: bool| log(format!("never {v}"))}>"Off"</Checkbox>
            <button id="d" type="button" onClick={move || { a.set(true); b.set(false) }}>"Set"</button>
        </div>
    }
}

fn checkbox_in_form() -> Node {
    let a = use_state(|| false);
    jsx! {
        <form onChange={|e: AnyEvent| log(format!("change {}", e.checked()))} onSubmit={|e: AnyEvent| { e.prevent_default(); log("submit") }}>
            <Checkbox checked={a.get()} onChange={move |v: bool| { log(format!("first {v}")); a.set(v) }}>"First"</Checkbox>
            <Checkbox checked onChange={|v: bool| log(format!("stays {v}"))}>"Stays"</Checkbox>
            <button id="r" type="reset">"Back"</button>
        </form>
    }
}

fn four() -> Vec<RadioOption> {
    vec![
        RadioOption::new("a", "First"),
        RadioOption::new("b", jsx!(<b>"Second"</b>)).desc("What it is"),
        RadioOption::new("c", "Third").desc(jsx!(<i>"why"</i>)).disabled(true),
        RadioOption::new("d", "Fourth"),
    ]
}
fn radio_shapes() -> Node {
    let two: Vec<_> = four().into_iter().take(2).collect();
    jsx! { <>
        <RadioGroup options={four()} value={Str::from("b")} onChange={|_: Str| {}} aria-label="Kinds" className="mine" />
        <RadioGroup options={four()} value={None} disabled onChange={|_: Str| {}} optionAlign={OptionAlign::Center} />
        <RadioGroup options={two} value={Str::from("a")} onChange={|_: Str| {}} renderContent={|(o, checked): (RadioOption, bool)| jsx!(<u>{o.name} " " {checked.to_string()}</u>)} />
        <RadioGroup options={Vec::new()} value={None} onChange={|_: Str| {}} />
    </> }
}
#[component]
fn Radios() -> Node {
    let a = use_state(|| None::<Str>);
    jsx! { <>
        <button id="x" type="button">"Before"</button>
        <RadioGroup options={four()} value={a.get()} onChange={move |v: Str| { log(format!("picked {v}")); a.set(Some(v)) }} aria-label="One" />
        <RadioGroup options={four()} value={Str::from("b")} onChange={|v: Str| log(format!("stays {v}"))} aria-label="Two" />
        <button id="y" type="button" onClick={move || a.set(Some("d".into()))}>"After"</button>
    </> }
}
fn radio_use() -> Node {
    jsx!(<div onClick={|| log("outside")}><Radios /></div>)
}
fn radio_in_form() -> Node {
    jsx! {
        <form onClick={|e: MouseEvent| log(format!("click {}", e.target_element().map_or(String::new(), |t| t.node_name())))}
            onChange={|e: AnyEvent| log(format!("change {}", e.value()))}><Radios /><button id="r" type="reset">"Back"</button></form>
    }
}

fn inline_shapes() -> Node {
    jsx! { <>
        <InlineEdit value="name" onSave={|_: String| work(async {})} prefix=":" suffix=":" width="100%" className="mine" inputClassName="in" buttonClassName="but" />
        <InlineEdit value="" onSave={|_: String| work(async {})} placeholder="Write" />
        <InlineEdit value=" " onSave={|_: String| work(async {})} width={px(200)} />
    </> }
}
fn inline_use() -> Node {
    let text = use_state(|| Str::from("name"));
    let save = move |v: String| {
        log(format!("save {v}"));
        work(async move {
            view::sleep(40).await;
            text.set(v.into());
        })
    };
    jsx! { <>
        <InlineEdit value={text.get()} maxLength={8usize} prefix=":" suffix=":" getValidationError={|v: String| (v.len() == 1).then(|| Str::from("Too short"))} onSave={save} />
        <InlineEdit value={text.get()} allowEmpty onSave={|v: String| { log(format!("kept {v}")); work(async {}) }} placeholder="Write" />
        <button id="x" type="button">"After"</button>
    </> }
}

#[derive(Clone, PartialEq)]
struct Person {
    name: String,
    code: String,
    about: String,
    is_open: bool,
}
fn person(name: &str, code: &str, about: &str, is_open: bool) -> Person {
    Person { name: name.into(), code: code.into(), about: about.into(), is_open }
}
fn form() -> Node {
    let form = use_form(|| person("Ada", "", "", false));
    let submit = move |values: Person| {
        let Person { name, code, about, is_open } = &values;
        log(format!(r#"send {{"name":"{name}","code":"{code}","about":"{about}","isOpen":{is_open}}}"#));
        work(async move {
            view::sleep(40).await;
            if values.code == "bad" {
                form.set_error("code", FieldError::server("Not known"));
            }
        })
    };
    let is_open = form.control(field!(is_open), Rules::new());
    let name_rules = Rules::new()
        .required("Name it")
        .max_length(6, "Too long")
        .pattern(|text| !text.contains(|c: char| c.is_ascii_digit()), "No digits")
        .validate(|name, all: &Person| (*name == all.code).then(|| "Same".into()));
    let dirty: Vec<_> = [
        form.is_field_dirty(field!(about)).then_some("about"),
        form.is_field_dirty(field!(code)).then_some("code"),
        form.is_field_dirty(field!(is_open)).then_some("isOpen"),
        form.is_field_dirty(field!(name)).then_some("name"),
    ].into_iter().flatten().collect();
    let state = [form.watch(field!(name)), form.is_dirty().to_string(), dirty.join(","), form.is_submitting().to_string()].join(" ");
    jsx! { <>
        <Form onSubmit={form.submit(submit)} aria-label="Person" id="form" style={style! { "color" => "red" }} onReset={|| log("reset")} onKeyDown={|e: KeyboardEvent| log(format!("key {}", e.key()))}>
            <Input {..form.register(field!(name), name_rules)} label="Name" error={form.error("name")} />
            <Input {..form.register(field!(code), Rules::new().min_length(2, "Too short"))} label="Code" error={form.error("code")} />
            <Input {..form.register(field!(about), Rules::new())} label="About" error={form.error("about")} />
            <Switch label="Open" value={is_open.value} onChange={is_open.on_change} />
        </Form>
        <p>{state}</p>
        <button id="send" type="button" onClick={move || view::spawn(form.handle_submit(Callback::new(submit)))}>"Send"</button>
        <button id="set" type="button" onClick={move || form.set_value(field!(name), "x1".into(), SetValue { should_dirty: true, should_validate: true })}>"Set"</button>
        <button id="quiet" type="button" onClick={move || form.set_value(field!(code), "quiet".into(), SetValue::default())}>"Quiet"</button>
        <button id="error" type="button" onClick={move || { form.set_error("about", "Hm"); form.set_error("root", "All") }}>"Error"</button>
        <button id="clear" type="button" onClick={move || form.clear_error("about")}>"Clear"</button>
        <button id="field" type="button" onClick={move || form.reset_field(field!(name), true)}>"Field"</button>
        <button id="to" type="button" onClick={move || form.reset(person("New", "1", "b", true))}>"To"</button>
        <button id="back" type="button" onClick={move || form.reset_to_defaults()}>"Back"</button>
    </> }
}

#[derive(Clone, PartialEq)]
struct Named {
    name: String,
}
fn form_remote() -> Node {
    let remote = use_state(|| None::<(&'static str, String)>);
    let form = use_form(|| Named { name: String::new() });
    let RemoteFormReset { reset_to_remote_values, commit_remote_values } = use_remote_form_reset(
        form,
        remote.get().map(|(id, _)| id),
        remote.get(),
        None,
        |(_, name)| Named { name: name.clone() },
        |(_, name), why| {
            let why = match format!("{why:?}").as_str() {
                "Initial" => "initial",
                "IdentityChange" => "identity-change",
                "RemoteClean" => "remote-clean",
                "Commit" => "commit",
                _ => "explicit-reset",
            };
            log(format!("apply {name} {why}"));
        },
    );
    jsx! { <>
        <Input {..form.register(field!(name), Rules::new())} label="Name" />
        <p>{form.is_dirty().to_string()}</p>
        <button id="a" type="button" onClick={move || remote.set(Some(("1", "one".into())))}>"One"</button>
        <button id="b" type="button" onClick={move || remote.set(Some(("1", "other".into())))}>"Other"</button>
        <button id="c" type="button" onClick={move || remote.set(Some(("2", "two".into())))}>"Two"</button>
        <button id="d" type="button" onClick={reset_to_remote_values}>"Back"</button>
        <button id="e" type="button" onClick={move || commit_remote_values.call(("2", form.values().name))}>"Keep"</button>
    </> }
}
fn form_textarea() -> Node {
    let form = use_form(|| Named { name: "one".into() });
    jsx! {
        <Form onSubmit={form.submit(|values| { log(format!("send {}", values.name)); work(async {}) })}>
            <Textarea {..form.register(Field { name: "text", ..field!(name) }, Rules::new().required(""))} label="Text" error={form.error("text")} />
            <button id="set" type="button" onClick={move || form.set_value(Field { name: "text", ..field!(name) }, "a\nb".into(), SetValue::DIRTY)}>"Set"</button>
            <button id="send" type="submit">"Send"</button>
        </Form>
    }
}

fn slider_shapes() -> Node {
    let below = ResetButtonPlacement::Below;
    let mark = |mark: f64| if mark == 4.0 { Node::Empty } else { jsx!(<b>{mark} "x"</b>) };
    jsx! {
        <div style={style! { "width" => px(400), "margin" => "20px 0" }}>
            <Slider defaultValue={10.0} factoryDefaultValue={50.0} className="mine" ariaLabel="Named" ariaValueText="ten" />
            <Slider defaultValue={30.0} factoryDefaultValue={50.0} disabled mini ariaLabelledBy="other" barStyles={style! { "background-color" => "red", "height" => px(9) }} fillStyles={style! { "background-color" => "blue" }}><i>"in"</i></Slider>
            <Slider defaultValue={50.0} factoryDefaultValue={50.0} minValue={-20.0} maxValue={120.0} step={5.0} showResetButton markers={vec![0.0, 50.0, 100.0]} value={33.0} />
            <Slider defaultValue={2.0} factoryDefaultValue={2.0} markers={vec![8.0, 1.0, 2.0, 4.0]} equidistant stickToMarkers markerPosition={MarkerPosition::Below} value={3.2} showResetButton resetTooltip="Back" onMarkerRender={mark} />
            <Slider defaultValue={1.5} factoryDefaultValue={1.0} minValue={0.5} maxValue={3.0} step={0.1} showResetButton resetButtonPlacement={below} resetLabel="Go back" resetAccessory={jsx!(<u>"more"</u>)} />
            <Slider defaultValue={1.0} factoryDefaultValue={1.0} minValue={1.0} maxValue={1.0} showResetButton resetButtonPlacement={below} />
            <Slider defaultValue={1.0} factoryDefaultValue={1.0} markers={vec![5.0]} />
            <div style={style! { "height" => px(120) }}><Slider defaultValue={30.0} factoryDefaultValue={1.0} vertical /></div>
        </div>
    }
}
fn slider_tooltip() -> Node {
    let text = |end: &'static str| move |v: f64| format!("{v}{end}").into_node();
    jsx! {
        <div style={style! { "width" => px(400), "margin" => "20px 0", "padding-top" => px(60) }}>
            <Slider defaultValue={0.0} factoryDefaultValue={0.0} step={1.0} onValueRender={|v: f64| jsx!(<b>{v}" and more words"</b>)} />
            <Slider defaultValue={50.0} factoryDefaultValue={0.0} step={1.0} onValueRender={text("%")} />
            <Slider defaultValue={1.0} factoryDefaultValue={2.0} markers={vec![1.0, 2.0, 5.0]} stickToMarkers onValueRender={text("")} />
            <div style={style! { "position" => "fixed", "top" => px(0), "left" => px(300), "width" => px(200) }}>
                <Slider defaultValue={50.0} factoryDefaultValue={0.0} step={1.0} onValueRender={|v: f64| format!("high {v}").into_node()} />
            </div>
        </div>
    }
}
fn slider_use() -> Node {
    let a = use_state(|| 20.0);
    use_state(|| {
        for kind in ["slider-drag-start", "slider-drag-end"] {
            Listener::new(&dom::document(), kind, move |_: web::Event| log(kind)).forever();
        }
    });
    let log = |name: &'static str| move |v: f64| crate::log(format!("{name} {v}"));
    jsx! {
        <div style={style! { "width" => px(400), "margin" => "20px 0" }} onClick={|| crate::log("outside")} onPointerDown={|| crate::log("down")} onKeyDown={|e: KeyboardEvent| crate::log(format!("key {}", e.key()))}>
            <Slider defaultValue={20.0} factoryDefaultValue={40.0} value={a.get()} step={1.0} onValueChange={move |v: f64| { crate::log(format!("a {v}")); a.set(v) }} showResetButton onPointerInteractionChange={|v: bool| crate::log(format!("held {v}"))} />
            <Slider defaultValue={1.0} factoryDefaultValue={2.0} markers={vec![1.0, 2.0, 4.0, 8.0]} equidistant step={0.1} asValueChanges={log("as")} onValueChange={log("b")} stopEventPropagation showResetButton />
            <Slider defaultValue={1.0} factoryDefaultValue={2.0} markers={vec![1.0, 2.0, 5.0]} stickToMarkers onValueChange={log("c")} />
            <Slider defaultValue={a.get()} factoryDefaultValue={2.0} minValue={0.0} maxValue={50.0} step={0.5} onValueChange={log("d")} onReset={|| crate::log("reset")} showResetButton resetButtonPlacement={ResetButtonPlacement::Below} />
            <Slider defaultValue={a.get()} factoryDefaultValue={2.0} disabled={a.get() > 50.0} onValueChange={log("e")} />
            <div style={style! { "height" => px(120) }}><Slider defaultValue={30.0} factoryDefaultValue={1.0} vertical onValueChange={log("f")} /></div>
        </div>
    }
}
