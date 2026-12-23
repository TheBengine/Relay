// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use ui::combobox::{
    resolve_nearest_numeric_option, Combobox, ComboboxDensity, ComboboxMenuPlacement, ComboboxOption, CompactComboboxRow, CompactComboboxWidth, MaxMenuHeight,
};
use ui::components::form::{use_form, Form, Rules};
use ui::field;
use ui::relay_dialogs::{ChoiceRow, FlowOption};
use ui::utils::work;
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("combobox/states", states),
    ("combobox/mouse", mouse),
    ("combobox/keys", || kept_and_other(true, false)),
    ("combobox/empty value", || narrow(300, jsx!(<Kept start="" />))),
    ("combobox/typing", || kept_and_other(true, true)),
    ("combobox/typing not clearable", || narrow(300, jsx!(<Kept logsInput />))),
    ("combobox/clear", || narrow(300, jsx!(<Kept isClearable logsInput />))),
    ("combobox/select", select),
    ("combobox/rendered", rendered),
    ("combobox/rendered select", rendered_select),
    ("combobox/stays open", || narrow(300, jsx!(<Kept closeMenuOnSelect={false} blurInputOnSelect={false} />))),
    ("combobox/keeps focus", || narrow(300, jsx!(<Kept blurInputOnSelect={false} />))),
    ("combobox/opens on focus", || narrow(300, jsx!(<><Other /><Kept openMenuOnFocus /></>))),
    ("combobox/exact", || narrow(300, jsx!(<><Kept autoSelectExactMatch options={many()} start="3" /><Other low /></>))),
    ("combobox/exact filter", exact_filter),
    ("combobox/from input", from_input),
    ("combobox/numeric", numeric),
    ("combobox/many", || narrow(200, jsx!(<Kept options={many()} start="30" menuMinWidth={320.0} />))),
    ("combobox/many small", many_small),
    ("combobox/many tall", many_tall),
    ("combobox/wrap", || narrow(200, jsx!(<Kept wrapMenuText menuMinWidth={100.0} />))),
    ("combobox/top", || placed(300, 0, ComboboxMenuPlacement::Top, None)),
    ("combobox/top no room", || placed(0, 0, ComboboxMenuPlacement::Top, None)),
    ("combobox/bottom no room", || placed(540, 0, ComboboxMenuPlacement::Bottom, None)),
    ("combobox/flip", || placed(500, 0, ComboboxMenuPlacement::Auto, None)),
    ("combobox/right edge", || placed(0, 640, ComboboxMenuPlacement::Auto, Some(400.0))),
    ("combobox/loading", || narrow(300, jsx!(<Kept options={vec![]} start="" isLoading />))),
    ("combobox/later", later),
    ("combobox/refuses", refuses),
    ("combobox/two", || narrow(300, jsx!(<><Kept id="b" start="apple" /><Kept /></>))),
    ("combobox/scrolls", scrolls),
    ("combobox/rtl", rtl),
    ("combobox/changes", changes),
    ("combobox/by key then button", || narrow(300, jsx!(<Kept />))),
    ("combobox/form", in_form),
    ("combobox/rows", rows),
    ("combobox/choice row", choice_row),
];

fn fruits() -> Vec<ComboboxOption> {
    vec![
        ComboboxOption::new("apple", "Apple"),
        ComboboxOption::new("banana", "Banana"),
        ComboboxOption::new("cherry", "Cherry").disabled(true),
        ComboboxOption::new("damson", "Damson"),
        ComboboxOption::new("elder", "Elderberry with a rather long name that does not fit"),
    ]
}
fn many() -> Vec<ComboboxOption> {
    (0..40).map(|i| ComboboxOption::new(i.to_string(), format!("Number {i}"))).collect()
}
fn nothing(_: Option<Str>) {}
fn log_change(value: &Option<Str>) {
    log(format!("change {}", value.as_deref().unwrap_or("null")));
}
fn narrow(width: i32, children: Node) -> Node {
    jsx!(<div style={style! { "width" => px(width) }}>{children}</div>)
}

#[component]
fn Other(low: bool) -> Node {
    jsx!(<button id="other" type="button" style={style! { "margin-top" => low.then(|| px(340)), "display" => low.then_some("block") }}>"Other"</button>)
}

/// A combobox that keeps what it is given and says so.
#[component]
fn Kept(
    #[default("banana")] start: Str,
    #[default(fruits())] options: Vec<ComboboxOption>,
    #[default("a")] id: Str,
    label: Node,
    logs_input: bool,
    is_clearable: bool,
    #[default(true)] is_searchable: bool,
    #[default(true)] close_menu_on_select: bool,
    #[default(true)] blur_input_on_select: bool,
    open_menu_on_focus: bool,
    auto_select_exact_match: bool,
    auto_select_value_from_input: Option<Callback<(Str, Vec<ComboboxOption>), Option<Str>>>,
    filter_option: Option<Callback<(ComboboxOption, Str), bool>>,
    menu_min_width: Option<f64>,
    #[default(MaxMenuHeight::Usual)] max_menu_height: MaxMenuHeight,
    #[default(ComboboxMenuPlacement::Auto)] menu_placement: ComboboxMenuPlacement,
    #[default(ComboboxDensity::Default)] density: ComboboxDensity,
    wrap_menu_text: bool,
    is_loading: bool,
    render_option: Option<Callback<(ComboboxOption, bool), Node>>,
    render_value: Option<Callback<ComboboxOption, Node>>,
    dir: Option<Str>,
) -> Node {
    let value = use_state(|| Some(start));
    let on_input = Callback::new(|text: Str| log(format!("input {text}")));
    jsx! {
        <Combobox id={id} label={label} value={value.get()} options={options} isClearable={is_clearable} isSearchable={is_searchable}
            onChange={move |next: Option<Str>| { log_change(&next); value.set(next); }}
            onInputValueChange={logs_input.then_some(on_input)} closeMenuOnSelect={close_menu_on_select}
            blurInputOnSelect={blur_input_on_select} openMenuOnFocus={open_menu_on_focus} autoSelectExactMatch={auto_select_exact_match}
            autoSelectValueFromInput={auto_select_value_from_input} filterOption={filter_option} menuMinWidth={menu_min_width}
            maxMenuHeight={max_menu_height} menuPlacement={menu_placement} density={density} wrapMenuText={wrap_menu_text}
            isLoading={is_loading} renderOption={render_option} renderValue={render_value} dir={dir} />
    }
}

fn states() -> Node {
    let loud = |option: ComboboxOption| jsx!(<i>{option.label}"!"</i>);
    let column = style! { "width" => px(300), "display" => "flex", "flex-direction" => "column", "gap" => px(8) };
    jsx! {
        <div style={column}>
            <Combobox label="Fruit" description="What to eat" value="apple" options={fruits()} onChange={nothing} />
            <Combobox label={jsx!(<b>"Off"</b>)} description="Not now" value="apple" options={fruits()} onChange={nothing} disabled isClearable />
            <Combobox label="Wrong" error="Pick one" value="" options={fruits()} onChange={nothing} className="mine" data-flx="own" />
            <Combobox value="" options={fruits()} onChange={nothing} placeholder="Pick a fruit" aria-label="Fruit" tabIndex={3} />
            <Combobox value="banana" options={fruits()} onChange={nothing} isClearable isLoading density={ComboboxDensity::Compact} />
            <Combobox value="" options={fruits()} onChange={nothing} isClearable density={ComboboxDensity::CompactOverlay} isSearchable={false} />
            <Combobox value="banana" options={fruits()} onChange={nothing} renderValue={loud} isClearable />
            <Combobox value="banana" options={fruits()} onChange={nothing} renderValue={loud} density={ComboboxDensity::Compact} />
            <Combobox value="banana" options={fruits()} onChange={nothing} renderValue={loud} density={ComboboxDensity::CompactOverlay} dir="rtl" />
        </div>
    }
}
fn mouse() -> Node {
    narrow(300, jsx!(<><Kept label="Fruit" /><Other low /></>))
}
fn kept_and_other(labelled: bool, logs: bool) -> Node {
    let label = if labelled && !logs { "Fruit".into_node() } else { Node::Empty };
    narrow(300, jsx!(<><Kept label={label} isClearable logsInput={logs} /><Other low /></>))
}
fn select() -> Node {
    narrow(300, jsx!(<><Kept isSearchable={false} logsInput /><Other low /></>))
}
fn rendered() -> Node {
    let option = |(option, selected): (ComboboxOption, bool)| jsx!(<b>{option.label}{if selected { " (now)" } else { "" }}</b>);
    narrow(300, jsx!(<Kept renderValue={|option: ComboboxOption| jsx!(<i>{option.label}"!"</i>)} renderOption={option} isClearable />))
}
fn rendered_select() -> Node {
    let option = |(option, _): (ComboboxOption, bool)| match option.value.as_deref() {
        Some("apple") => Node::Empty,
        _ => jsx!(<b>{option.label}</b>),
    };
    narrow(300, jsx!(<Kept isSearchable={false} renderValue={|option: ComboboxOption| jsx!(<i>{option.label}"!"</i>)} renderOption={option} />))
}
fn exact_filter() -> Node {
    let filter = |(option, input): (ComboboxOption, Str)| {
        option.value.as_deref().unwrap_or_default().starts_with(&*input) || option.label == "Damson"
    };
    narrow(300, jsx!(<><Kept autoSelectExactMatch filterOption={filter} /><Other low /></>))
}
fn from_input() -> Node {
    let twice = |(input, _): (Str, Vec<ComboboxOption>)| input.parse::<u32>().ok().map(|n| Str::from((n * 2).to_string()));
    narrow(300, jsx!(<><Kept options={many()} start="3" autoSelectValueFromInput={twice} /><Other low /></>))
}
fn numeric() -> Node {
    let options = ["10", "250", "1000", "48000"].map(|value| ComboboxOption::new(value, format!("{value} Hz"))).to_vec();
    let nearest = |(input, options): (Str, Vec<ComboboxOption>)| resolve_nearest_numeric_option(&input, &options);
    narrow(300, jsx!(<><Kept options={options} start="10" autoSelectValueFromInput={nearest} /><Other low /></>))
}
fn many_small() -> Node {
    narrow(200, jsx!(<Kept options={many()} start="0" maxMenuHeight={MaxMenuHeight::Px(120.0)} density={ComboboxDensity::Compact} wrapMenuText />))
}
fn many_tall() -> Node {
    narrow(200, jsx!(<Kept options={many()} start="39" maxMenuHeight={MaxMenuHeight::Any} density={ComboboxDensity::CompactOverlay} />))
}
fn placed(top: i32, left: i32, placement: ComboboxMenuPlacement, menu: Option<f64>) -> Node {
    let style = style! { "width" => px(200), "margin-top" => (top > 0).then(|| px(top)), "margin-left" => (left > 0).then(|| px(left)) };
    jsx!(<div style={style}><Kept menuPlacement={placement} menuMinWidth={menu} /></div>)
}
fn later() -> Node {
    let options = use_state(Vec::new);
    narrow(300, jsx! {
        <>
            <Kept options={options.get()} />
            <button id="other" type="button" style={style! { "margin-top" => px(340), "display" => "block" }} onClick={move || options.set(fruits())}>"Load"</button>
        </>
    })
}
fn refuses() -> Node {
    narrow(300, jsx!(<Combobox id="a" value="banana" options={fruits()} onChange={|value: Option<Str>| log_change(&value)} />))
}
fn scrolls() -> Node {
    jsx! {
        <div id="box" style={style! { "width" => px(300), "height" => px(200), "overflow" => "auto" }}>
            <div style={style! { "height" => px(100) }} /><Kept /><div style={style! { "height" => px(600) }} />
        </div>
    }
}
fn rtl() -> Node {
    jsx!(<div style={style! { "width" => px(300) }} dir="rtl"><Kept dir="rtl" menuMinWidth={100.0} /></div>)
}
fn changes() -> Node {
    let n = use_state(|| 0);
    narrow(300, jsx! {
        <>
            <Combobox id="a" value={if n.get() % 2 == 1 { "apple" } else { "banana" }} options={fruits()}
                onChange={|value: Option<Str>| log_change(&value)} disabled={n.get() == 2} />
            <button id="other" type="button" style={style! { "margin-top" => px(340), "display" => "block" }} onClick={move || n.update(|n| *n += 1)}>"Next"</button>
        </>
    })
}

#[derive(Clone, PartialEq, Default)]
struct Inputs {
    fruit: Str,
}
fn in_form() -> Node {
    let form = use_form(|| Inputs { fruit: "banana".into() });
    let fruit = form.control(field!(fruit), Rules::new());
    let on_change = fruit.on_change.clone();
    narrow(300, jsx! {
        <Form onSubmit={form.submit(|values: Inputs| work(async move { log(format!("submit {}", values.fruit)) }))}>
            <Combobox id="a" label="Fruit" value={fruit.value} options={fruits()} onChange={move |value: Option<Str>| on_change.call(value.unwrap_or_default())} />
            <button id="other" type="submit" style={style! { "margin-top" => px(340), "display" => "block" }}>"Save"</button>
        </Form>
    })
}

fn rows() -> Node {
    let value = use_state(|| Some(Str::from("banana")));
    let change = move |next: Option<Str>| { log_change(&next); value.set(next); };
    let mut with_none = vec![ComboboxOption::none("Automatic")];
    with_none.extend(fruits());
    narrow(700, jsx! {
        <>
            <CompactComboboxRow label="Fruit" description="What to eat" value={value.get()} options={with_none} onChange={change} dataFlx="rows.one" />
            <CompactComboboxRow label="Off" value="apple" options={fruits()} onChange={nothing} disabled description="Not now"
                controlWidth={CompactComboboxWidth::Small} dataFlx="rows.two" className="mine" />
            <CompactComboboxRow label="None" value="" options={fruits()} onChange={nothing} placeholder="Pick a fruit" action={jsx!(<button type="button">"Reset"</button>)}
                controlWidth={CompactComboboxWidth::Large} dataFlx="rows.three" aria-label="Which" isLoading />
        </>
    })
}
fn choice_row() -> Node {
    let value = use_state(|| Str::from("one"));
    let options: Vec<_> = [("one", "First", false), ("two", "Second", false), ("three", "Third", true)]
        .map(|(value, label, disabled)| FlowOption { value: value.into(), label: label.into(), description: None, disabled })
        .into();
    narrow(700, jsx! {
        <>
            <ChoiceRow id="path" label="Path" description="Which way" value={value.get()} options={&options}
                onChange={move |next: Str| { log(format!("choice {next}")); value.set(next); }} />
            <ChoiceRow id="off" label="Off" value="two" options={options} disabled onChange={|_: Str| {}} />
        </>
    })
}
