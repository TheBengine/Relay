// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use icons::PlusIcon;
use ui::accordion::Accordion;
use ui::components::copy_button::CopyButton;
use ui::components::focus_ring_wrapper::FocusRingWrapper;
use ui::components::pagination::Pagination;
use ui::components::spinner::{Spinner, SpinnerSize};
use ui::emoji_tooltip::EmojiTooltipContent;
use ui::floating_pane::{Corner, FloatingPaneResizeHandles, ResizeEdge};
use ui::floating::Placement;
use ui::focus_ring::FocusRingScope;
use ui::popover::{Popout, PopoutRender, Popouts};
use ui::keybind_hint::{KeyCombo, KeybindHint, TooltipWithKeybind};
use ui::relay_dialogs::{Block, Field, FieldError, FlowBlock, FlowField, FlowFieldKind, FlowNumber, FlowOption, FlowText, FlowValue, LevelMeter, Refusal, SliderRow};
use ui::resizable_pane::{ResizablePaneHandles, SidePanelResizeHandle};
use ui::segmented_tabs::{SegmentedTab, SegmentedTabs, Semantics};
use ui::stepped_carousel::{SteppedCarousel, SteppedCarouselActions};
use ui::tabs::{TabItem, Tabs};
use ui::timeline_list::{TimelineList, TimelineListItem};
use ui::utils::copy_link::use_copy_link_handler;
use ui::utils::keyed_action_guard::KeyedActionGuard;
use ui::utils::list_queue::Queue;
use ui::utils::percentage_formatting::format_rounded_percentage;
use ui::utils::placeholder_gradient::deterministic_placeholder_gradient;
use ui::utils::relative_day_labels::{relative_day_label_capitalized, relative_day_label_lower};
use ui::utils::short_relative_time_labels::format_short_relative_time;
use ui::warning_alert::{WarningAlert, WarningAlertLink};
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("controls/spinner", spinner),
    ("controls/focus-ring-wrapper", focus_ring_wrapper),
    ("controls/copy-button", copy_button),
    ("controls/pagination", pagination),
    ("controls/tabs", tabs),
    ("controls/segmented-tabs", segmented_tabs),
    ("controls/keybind-hint", keybind_hint),
    ("controls/warning-alert", warning_alert),
    ("controls/timeline-list", timeline_list),
    ("controls/emoji-tooltip", emoji_tooltip),
    ("controls/accordion", accordion),
    ("controls/accordion-anchor", accordion_anchor),
    ("controls/stepped-carousel", stepped_carousel),
    ("controls/floating-pane", floating_pane),
    ("controls/floating-pane-ring", floating_pane_ring),
    ("controls/resizable-pane", resizable_pane),
    ("controls/resizable-pane-popout", resizable_pane_popout),
    ("controls/relay-blocks", relay_blocks),
    ("controls/relay-fields", relay_fields),
    ("controls/helpers", helpers),
];

const PICTURE: &str = "data:image/svg+xml,%3Csvg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"%3E%3Crect width=\"8\" height=\"8\" fill=\"red\"/%3E%3C/svg%3E";

fn spinner() -> Node {
    jsx! { <>
        <Spinner />
        <Spinner size={SpinnerSize::Small} className="mine" />
        <Spinner size={SpinnerSize::Large} />
    </> }
}

fn focus_ring_wrapper() -> Node {
    jsx! { <>
        <FocusRingWrapper>
            <button type="button" id="a" className="plain" onClick={|| log("a")}>"A"</button>
        </FocusRingWrapper>
        <FocusRingWrapper focusRingOffset={4.0} className="outer" title="Outer" style={style! { "color" => "red", "width" => px(80) }} onClick={|| log("outer")}>
            <button type="button" id="b" className="inner" style={style! { "width" => px(120) }} onClick={|| log("inner")}>"B"</button>
        </FocusRingWrapper>
        <FocusRingWrapper focusRingEnabled={false} aria-label="Named">
            <div tabIndex={0} role="button" id="c">"C"</div>
        </FocusRingWrapper>
    </> }
}

fn copy_button() -> Node {
    jsx! { <>
        <CopyButton value="first text" label="Copy code" buttonClassName="c" />
        <CopyButton value="second" label="Copy code" className="a" visibleClassName="b" buttonClassName="c" iconClassName="d" />
        <CopyButton value="third" label="Copy code" buttonClassName="c" disabled />
    </> }
}

fn pagination() -> Node {
    let page = use_state(|| 1u32);
    let jump = Callback::new(move |next: u32| {
        log(&format!("page {next}"));
        page.set(next);
    });
    jsx! { <>
        <Pagination currentPage={page.get()} totalPages={20} visiblePageSlots={7} onJumpToPage={jump.clone()} />
        <Pagination currentPage={page.get()} totalPages={20} visiblePageSlots={5} onJumpToPage={jump.clone()} className="mine" />
        <Pagination currentPage={2} totalPages={3} visiblePageSlots={7} onJumpToPage={jump.clone()} />
        <Pagination currentPage={10} totalPages={2000} visiblePageSlots={7} onJumpToPage={jump.clone()} disabled />
        <Pagination currentPage={1} totalPages={1} visiblePageSlots={7} onJumpToPage={jump} />
    </> }
}

/// The chosen tab, and what choosing another one does.
fn use_tab() -> (Str, Callback<Str>) {
    let tab = use_state(|| Str::from("one"));
    let change = Callback::new(move |next: Str| {
        log(&format!("tab {next}"));
        tab.set(next);
    });
    (tab.get(), change)
}

fn tabs() -> Node {
    let (tab, change) = use_tab();
    let item = |key: &'static str, label: &'static str| TabItem { key: key.into(), label: label.into_node() };
    let first = vec![item("one", "One"), TabItem { key: "two".into(), label: jsx!(<b>"Two"</b>) }, item("three", "Three")];
    let second = vec![item("one", "One"), item("two", "Two"), item("three", "Three")];
    jsx! { <>
        <Tabs tabs={first} activeTab={tab.clone()} onTabChange={change.clone()} idPrefix="p" />
        <div dir="rtl">
            <Tabs tabs={second} activeTab={tab} onTabChange={change} className="mine" />
        </div>
    </> }
}

fn segmented_tabs() -> Node {
    let (tab, change) = use_tab();
    let item = |id: &'static str, label: &'static str, icon: Node| SegmentedTab { id: id.into(), label: label.into(), icon };
    let tabs = vec![item("one", "One", Node::Empty), item("two", "Two", jsx!(<PlusIcon size={16} />)), item("three", "Three", Node::Empty)];
    jsx! { <>
        <SegmentedTabs tabs={tabs.clone()} selectedTab={tab.clone()} onTabChange={change.clone()} ariaLabel="Views" />
        <SegmentedTabs tabs={tabs.clone()} selectedTab={tab} onTabChange={change.clone()} className="mine" semantics={Semantics::Radio} />
        <SegmentedTabs tabs={tabs} selectedTab="none" onTabChange={change} />
    </> }
}

fn keybind_hint() -> Node {
    let key = |key: &'static str| KeyCombo { key: key.into(), ..KeyCombo::default() };
    jsx! { <>
        <KeybindHint combo={KeyCombo { ctrl_or_meta: true, ..key("k") }} />
        <KeybindHint combo={KeyCombo { alt: true, shift: true, ..key("ArrowUp") }} />
        <KeybindHint combo={KeyCombo { ctrl: true, meta: true, ..key(" ") }} />
        <KeybindHint combo={KeyCombo { code: Some("KeyM".into()), ctrl: true, shift: true, ..key("") }} />
        <KeybindHint combo={KeyCombo { shift: true, ..key("Shift") }} />
        <KeybindHint combo={key("Escape")} />
        <KeybindHint combo={key("Enter")} />
        <KeybindHint combo={key("Backspace")} />
        <KeybindHint combo={KeyCombo { ctrl: true, ..key("Tab") }} />
        <KeybindHint combo={key("F5")} />
        <KeybindHint combo={KeyCombo { alt: true, ..key("PageDown") }} />
        <KeybindHint combo={key("Delete")} />
        <KeybindHint combo={KeyCombo { ctrl_or_meta: true, ..key("/") }} />
        <KeybindHint combo={key("")} />
        <TooltipWithKeybind label="Search" combo={KeyCombo { ctrl_or_meta: true, ..key("k") }} />
        <TooltipWithKeybind label="Mute" hint="Hold to talk" />
        <TooltipWithKeybind label="Both" hint="And this" combo={KeyCombo { ctrl: true, shift: true, ..key("m") }} />
        <TooltipWithKeybind label="None" hint="" combo={key("")} />
    </> }
}

fn warning_alert() -> Node {
    let link = WarningAlertLink { label: "Read more".into_node(), on_click: Callback::new(|()| log("link")) };
    jsx! { <>
        <WarningAlert>"Only a text."</WarningAlert>
        <WarningAlert title="Careful" className="mine" data-flx="own">"This "<b>"cannot"</b>" be undone."</WarningAlert>
        <WarningAlert title="More" link={link} actions={jsx!(<button type="button">"Act"</button>)}>"With all of it, and a text long enough that it has to go on in a second line when the window is this narrow, which it is."</WarningAlert>
    </> }
}

fn timeline_list() -> Node {
    let item = |key: &'static str, content: Node| TimelineListItem { key: key.into(), content };
    jsx! { <>
        <TimelineList items={vec![item("a", "First".into_node()), item("b", jsx!(<b>"Second"</b>)), item("c", "Third".into_node())]} />
        <TimelineList ordered clampLines className="mine" data-flx="own" items={vec![item("a", "Long words again and again. ".repeat(40).into_node()), item("b", "Short".into_node())]} />
        <TimelineList items={vec![]} />
    </> }
}

fn emoji_tooltip() -> Node {
    jsx! { <>
        <EmojiTooltipContent emoji={jsx!(<span>"☺"</span>)} emojiUrl={PICTURE} primaryContent=":smile:" subtext="From here" />
        <EmojiTooltipContent emojiUrl={PICTURE} emojiAlt="red" emojiKey="r" primaryContent={jsx!(<b>":red:"</b>)} className="mine" emojiClassName="own" />
        <EmojiTooltipContent emojiUrl={PICTURE} primaryContent="Ada reacted" isLoading interactive onClick={|| log("click")} />
        <EmojiTooltipContent subtext="Only this" onClick={|| log("second")} />
    </> }
}

/// What moves is shown only after a press, so that the steps can wait until it stands still.
#[component]
fn Later(children: Node) -> Node {
    let open = use_state(|| false);
    if open.get() { children } else { jsx!(<button type="button" onClick={move || open.set(true)}>"Show"</button>) }
}

fn accordion() -> Node {
    let open = use_state(|| false);
    let act = jsx!(<button type="button" id="act" onClick={|| log("act")}>"Act"</button>);
    jsx! {
        <Later>
            <Accordion id="one" title="Plain" defaultExpanded><p>"Inside one"</p></Accordion>
            <Accordion id="two" title={jsx!(<b>"Full"</b>)} description="With words under it" className="mine" headerAction={act} onExpandedChange={|next: bool| log(&format!("two {next}"))}><p>"Inside two"</p></Accordion>
            <Accordion id="three" title="Compact" description="Told from outside" compact expanded={open.get()}
                onExpandedChange={move |next: bool| {
                    log(&format!("three {next}"));
                    open.set(next);
                }}><p>"Inside three"</p></Accordion>
            <Accordion id="four" title="Stays shut" expanded={false} onExpandedChange={|next: bool| log(&format!("four {next}"))}>"Never"</Accordion>
        </Later>
    }
}

fn accordion_anchor() -> Node {
    let open = use_state(|| "a");
    let one = |id: &'static str| jsx! {
        <Accordion key={id} id={id} title={id} expanded={open.get() == id} onExpandedChange={move |next: bool| open.set(if next { id } else { "" })}>
            <div style={style! { "height" => px(300) }}>"Inside "{id}</div>
        </Accordion>
    };
    jsx! {
        <div data-settings-scroll-container="" id="box" style={style! { "height" => px(200), "overflow-y" => "auto", "overflow-anchor" => "none" }}>
            {["a", "b", "c"].map(one).to_vec()}
            <div style={style! { "height" => px(400) }} />
        </div>
    }
}

fn stepped_carousel() -> Node {
    let steps = ["first", "second", "third"];
    let step = use_state(|| "first");
    let lines = use_state(|| 1);
    let now = step.get();
    let names: Vec<Str> = steps.map(Str::from).to_vec();
    jsx! {
        <Later>
            <SteppedCarousel step={now} steps={names.clone()} ariaLabel="Steps" focusOnStepChange onStepShown={|shown: Str| log(&format!("shown {shown}"))}>
                <p>"Step "{now}</p>
                {(now == "second").then(|| jsx!(<><button type="button" disabled>"No"</button><input id="field" /></>))}
                {(now == "third").then(|| jsx!(<div data-step-focus="true" tabIndex={0} style={style! { "height" => px(90) }}>"Here"</div>))}
                {(0..lines.get()).map(|line| jsx!(<p key={line}>"Line"</p>)).collect::<Vec<_>>()}
                <SteppedCarouselActions className="mine" id="actions"><button type="button" onClick={move || lines.set(lines.get() + 1)}>"More"</button></SteppedCarouselActions>
            </SteppedCarousel>
            <SteppedCarousel step={now} steps={names} data-flx="own"><p>"Again "{now}</p></SteppedCarousel>
            {steps.map(|name| jsx!(<button key={name} type="button" id={name} onClick={move || step.set(name)}>{name}</button>)).to_vec()}
        </Later>
    }
}

fn floating_pane() -> Node {
    let pane = || style! { "position" => "relative", "width" => px(200), "height" => px(90), "margin" => px(20), "background" => "#444" };
    let panes = [Corner::TopLeft, Corner::TopRight, Corner::BottomRight, Corner::BottomLeft].map(|corner| jsx! {
        <div style={pane()} onDoubleClick={|| log("pane")}>
            <FloatingPaneResizeHandles
                onResizeStart={|(edge, e): (ResizeEdge, PointerEvent)| log(&format!("start {} {}", edge.as_str(), e.client_x()))}
                label={format!("Resize {}", ResizeEdge::from(corner).as_str())}
                gripCorner={corner}
                onGripKeyDown={|e: KeyboardEvent| log(&format!("key {}", e.key()))}
                onGripDoubleClick={|_: MouseEvent| log("double")}
            />
        </div>
    });
    Node::fragment(panes.to_vec())
}

fn floating_pane_ring() -> Node {
    let container = use_ref(|| None::<HtmlElement>);
    let size = use_state(|| 100);
    let key_down = move |e: KeyboardEvent| if e.key() == "ArrowRight" { size.set(size.get() + 20) };
    let at = style! {
        "position" => "absolute", "left" => px(50 + size.get()), "top" => px(size.get()),
        "width" => px(200), "height" => px(90), "background" => "#444",
    };
    jsx! {
        <div ref={container} style={style! { "position" => "relative", "height" => px(400) }}>
            <FocusRingScope containerRef={container}>
                <div style={at}>
                    <FloatingPaneResizeHandles onResizeStart={|_: (ResizeEdge, PointerEvent)| ()} label="Resize" gripCorner={Corner::BottomRight}
                        onGripKeyDown={key_down} onGripDoubleClick={|_: MouseEvent| ()} />
                </div>
            </FocusRingScope>
        </div>
    }
}

fn resizable_pane_popout() -> Node {
    crate::menus::start();
    let render = |_: PopoutRender| jsx! {
        <div style={style! { "position" => "relative", "width" => px(200), "height" => px(120), "background" => "#444" }}>
            <ResizablePaneHandles labels={|edge: ResizeEdge| Str::from(format!("Resize {}", edge.as_str()))} getHandleProps={|_: ResizeEdge| Attrs::new()} />
        </div>
    };
    let places = [("bottom-start", Placement::BOTTOM_START), ("right-end", Placement::RIGHT_END), ("bottom", Placement::BOTTOM)];
    jsx! { <>
        <Popouts />
        {places.map(|(id, place)| jsx! {
            <Popout key={id} position={place} render={render}><button type="button" id={id} style={style! { "margin" => px(80) }}>{id}</button></Popout>
        }).to_vec()}
    </> }
}

fn resizable_pane() -> Node {
    let width = use_state(|| 200.0);
    let props = |edge: ResizeEdge| {
        Attrs::new()
            .on("pointerdown", move || log(&format!("down {}", edge.as_str())))
            .on("keydown", move |e: KeyboardEvent| log(&format!("{} {}", edge.as_str(), e.key())))
    };
    jsx! { <>
        <div style={style! { "position" => "relative", "width" => px(200), "height" => px(120), "margin" => px(20), "background" => "#444" }}>
            <ResizablePaneHandles labels={|edge: ResizeEdge| Str::from(format!("Resize {}", edge.as_str()))} getHandleProps={props} />
        </div>
        <div style={style! { "position" => "absolute", "inset-inline-end" => px(0), "width" => px(width.get()), "height" => px(200), "background" => "#444" }}>
            <SidePanelResizeHandle width={width.get()} data-flx="own" onResize={move |next: f64| {
                log(&format!("width {next}"));
                width.set(next.clamp(100.0, 300.0));
            }} />
        </div>
    </> }
}

fn relay_blocks() -> Node {
    let code = |text: &'static str, copy: Option<&'static str>| FlowBlock::Code { text: text.into(), copy: copy.map(Str::from) };
    let status = |text: &'static str, busy| FlowBlock::Status { text: text.into(), busy };
    let blocks = [
        FlowBlock::Text("Text".into()), FlowBlock::Note("Note".into()), FlowBlock::Success("It worked".into()), FlowBlock::Error("It did not".into()),
        FlowBlock::Warning { title: "Careful".into(), text: "Think first".into() }, status("Working", true), status("Working…", true),
        status("Idle", false), code("ABCD-1234", Some("abcd")), code("No copy", None),
        FlowBlock::Progress { value: 0.425, text: "Two of five".into() }, FlowBlock::Link { text: "Read".into(), url: "https://example.com/".into() },
    ];
    let refusal = |message: &'static str, field: Option<&'static str>| Refusal { message: message.into(), field: field.map(Str::from) };
    jsx! { <>
        {blocks.map(|block| jsx!(<Block block={block} />)).to_vec()}
        <FieldError />
        <FieldError error={refusal("For all", None)} field="name" />
        <FieldError error={refusal("For the name", Some("name.first"))} field="name" />
        <FieldError error={refusal("For another", Some("age"))} field="name" />
        <LevelMeter level={0.3} />
        <LevelMeter level={1.4} marker={0.5} />
        <LevelMeter level={-1.0} marker={0.0} />
    </> }
}

fn fields() -> Vec<FlowField> {
    let field = |id: &'static str, label: &'static str, kind| FlowField { id: id.into(), label: label.into(), kind };
    let option = |value: &'static str, label: &'static str| FlowOption { value: value.into(), label: label.into(), ..FlowOption::default() };
    let options = vec![FlowOption { description: Some("Fits".into()), ..option("a", "Small") }, option("b", "Large"), FlowOption { disabled: true, ..option("c", "Huge") }];
    let number = FlowNumber { value: 3.0, min: 0.0, max: 10.0, unit: Some("dB".into()), default: Some(5.0), ..FlowNumber::default() };
    vec![
        field("name", "Name", FlowFieldKind::Text(FlowText { value: "Ada".into(), placeholder: Some("Yours".into()), max: Some(8), error: None })),
        field("secret", "Password", FlowFieldKind::Password(FlowText { error: Some("Too short".into()), ..FlowText::default() })),
        field("size", "Size", FlowFieldKind::Choice { value: "b".into(), options, error: Some("Pick one".into()) }),
        field("ok", "Fine", FlowFieldKind::Check { description: Some("With it".into()), value: false }),
        field("gain", "Gain", FlowFieldKind::Number(number)),
    ]
}

fn relay_fields() -> Node {
    let shown = use_state(fields);
    let input = move |(id, value): (Str, FlowValue)| {
        log(&match &value {
            FlowValue::Text(text) => format!("{id} {text}"),
            FlowValue::Bool(yes) => format!("{id} {yes}"),
            FlowValue::Number(number) => format!("{id} {number}"),
        });
        shown.update(|fields| {
            let Some(field) = fields.iter_mut().find(|field| field.id == id) else { return };
            match (&mut field.kind, value) {
                (FlowFieldKind::Text(of), FlowValue::Text(text)) => of.value = text.to_uppercase().into(),
                (FlowFieldKind::Choice { value, .. }, FlowValue::Text(text)) => *value = text,
                (FlowFieldKind::Check { value, .. }, FlowValue::Bool(yes)) => *value = yes,
                (FlowFieldKind::Number(of), FlowValue::Number(number)) => of.value = number,
                _ => {}
            }
        });
    };
    let shown_fields = shown.get().into_iter().map(|field| {
        let enter = (&*field.id != "secret").then(|| Callback::new(|()| log("enter")));
        jsx!(<Field key={&field.id} autoFocus={&*field.id == "name"} onEnter={enter} onInput={input} field={field.clone()} />)
    });
    jsx! { <>
        {shown_fields.collect::<Vec<_>>()}
        <SliderRow id="share" label={jsx!(<i>"Share"</i>)} description="Of it all" value={0.5} min={0.0} max={1.5} factoryDefault={1.0} scale={100.0} unit="%" onChange={|value: f64| log(&format!("share {value}"))} />
        <button type="button" id="other" onClick={move || shown.set(fields())}>"Back"</button>
    </> }
}

fn doubling() -> Queue<i32, i32> {
    let tries = std::cell::Cell::new(0);
    Queue::new(100, move |message, complete| {
        log(&format!("drain {message}"));
        if message == 2 && tries.replace(tries.get() + 1) == 0 { complete.retry(None) } else { complete.done(message * 2) }
    })
}

fn helpers() -> Node {
    let guard = use_state(KeyedActionGuard::new);
    let queue = use_ref(doubling);
    let copy = use_copy_link_handler(Some("https://example.com/a".into()), true);
    let copy_nothing = use_copy_link_handler(Some("".into()), true);
    let ago = |seconds: f64| base::time::now() - seconds * 1000.0;
    let day = 86400.0;
    let ages = [10.0, 90.0, 3.0 * 3600.0, 2.0 * day, 9.0 * day, 60.0 * day, 800.0 * day].map(|age| format_short_relative_time(ago(age), false));
    let days = [-1, 0, 1, 5, -40].map(|day| format!("{} {}", relative_day_label_lower("da", day), relative_day_label_capitalized("en-US", day)));
    let seeds = ["", "device", "a", "b", "c", "seven", "Æble 😀"].map(|seed| {
        let background = deterministic_placeholder_gradient(seed);
        jsx!(<div key={seed}><div style={style! { "height" => px(24), "background" => &background }} />{&background}</div>)
    });
    jsx! { <>
        {seeds.to_vec()}
        <p>{[0.0, 12.5, -2.5, 99.6, 1234.0].map(|value| format_rounded_percentage("da", value)).join(" | ")}</p>
        <p>{days.join(" | ")}</p>
        <p>{ages.join(" | ")}" "{format_short_relative_time(ago(6.0), true)}</p>
        <button type="button" id="queue" onClick={move || queue.with(|queue| {
            [1, 2, 3].into_iter().for_each(|n| queue.enqueue(n, |result| log(&format!("result {result}"))));
            log(&format!("waiting {} {}", queue.len(), queue.peek().unwrap_or(0)));
        })}>"Queue"</button>
        <button type="button" id="begin" onClick={move || guard.with(|guard| log(&format!("begin {} {}", guard.begin("a"), guard.begin("b"))))}>"Begin"</button>
        <button type="button" id="release" onClick={move || guard.with(|guard| {
            guard.release("a");
            guard.schedule_release("b");
        })}>"Release"</button>
        <button type="button" id="copy" onClick={move || {
            let (copying, nothing) = (copy.run(), copy_nothing.run());
            view::spawn(async move { log(&format!("copied {} {}", copying.await, nothing.await)) });
        }}>"Copy"</button>
    </> }
}
