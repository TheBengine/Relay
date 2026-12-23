// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::menus::start;
use crate::toasts::b;
use crate::{log, Scene};
use icons::CrownIcon;
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::{modal, ModalBackdropTone, ModalSize, ModalStack, ModalTransitionPreset};
use ui::state::live_resize::set_live_resizing;
use ui::state::{ModalRender, ModalType};
use ui::toast::Toasts;
use ui::{Button, ButtonVariant};
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("dialogs/sizes", sizes),
    ("dialogs/closing", closing),
    ("dialogs/back", || page(vec![open("plain", PLAIN), open("told", More { on_close: true, ..PLAIN })])),
    ("dialogs/keyboard", keyboard),
    ("dialogs/scrolling", scrolling),
    ("dialogs/presets", presets),
    ("dialogs/parts", parts),
    ("dialogs/stacked", || page(vec![("open", Box::new(|| modal_commands::push(|| jsx! { <Nested level={1} /> })))])),
    ("dialogs/background", background),
    ("dialogs/commands", || page(vec![("keyed", Box::new(|| modal_commands::push_with_key(|| counted("first"), "mine")))])),
    ("dialogs/fun", || jsx! { <><Page all={Buttons::new(vec![("open", Box::new(|| modal_commands::push(|| counted("again"))))])}><Toasts /></Page></> }),
    ("dialogs/alone", alone),
    ("dialogs/resizing", resizing),
];

pub type Opens = Vec<(&'static str, Box<dyn Fn()>)>;
#[derive(Clone)]
struct Buttons(std::rc::Rc<Opens>);
impl PartialEq for Buttons {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Buttons {
    fn new(all: Opens) -> Self {
        Self(std::rc::Rc::new(all))
    }
}

#[component]
fn Page(all: Buttons, children: Node) -> Node {
    use_effect((), || modal_commands::pop_all);
    let one = |(at, (id, _)): (usize, &(&'static str, Box<dyn Fn()>))| {
        jsx! { <button type="button" key={*id} id={*id} onClick={with!((all) move || (all.0[at].1)())}>{*id}</button> }
    };
    jsx! { <>{all.0.iter().enumerate().map(one).collect::<Vec<_>>()}{children}<ModalStack /></> }
}
pub fn page(all: Opens) -> Node {
    start();
    jsx! { <Page all={Buttons::new(all)} /> }
}

#[derive(Clone, Copy)]
struct More {
    size: ModalSize,
    preset: ModalTransitionPreset,
    tone: ModalBackdropTone,
    count: usize,
    slot: fn() -> Node,
    on_close: bool,
    on_complete: bool,
    forgetful: bool,
    is_own: bool,
}

fn footer() -> Node {
    jsx! {
        <modal::Footer>
            <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop}>"Cancel"</Button>
            <Button onClick={|| log("done")} id="done">"Done"</Button>
        </modal::Footer>
    }
}
fn usual(more: More, title: &'static str, what: Node) -> Node {
    let lines = (0..more.count).map(|i| jsx! { <p key={i}>"Line "{i + 1}</p> });
    let own = if more.is_own { Attrs::new().set("id", "own-id").set("style", style! { "max-width" => px(300) }) } else { Attrs::new() };
    jsx! {
        <modal::Root data-flx="gallery.root" size={more.size} transitionPreset={more.preset} backdropTone={more.tone}
            backdropSlot={(more.slot)()} className={more.is_own.then_some(Str::from("mine"))} disableHistoryManagement={more.forgetful}
            onClose={more.on_close.then(|| Callback::new(|()| log("close")))}
            onAnimationComplete={more.on_complete.then(|| Callback::new(|()| log("complete")))} {..own}>
            <modal::Header title={title} />
            <modal::Content>
                <modal::ContentLayout>
                    <modal::Description>{what}</modal::Description>
                    <modal::InputGroup><input id="first" /><input id="second" /></modal::InputGroup>
                    {lines.collect::<Vec<_>>()}
                </modal::ContentLayout>
            </modal::Content>
            {footer()}
        </modal::Root>
    }
}
fn plain(more: More) -> Node {
    usual(more, "A window", "What it is about.".into_node())
}
const PLAIN: More = More {
    size: ModalSize::Medium,
    preset: ModalTransitionPreset::Default,
    tone: ModalBackdropTone::Default,
    count: 3,
    slot: || Node::Empty,
    on_close: false,
    on_complete: false,
    forgetful: false,
    is_own: false,
};
fn open(id: &'static str, more: More) -> (&'static str, Box<dyn Fn()>) {
    (id, Box::new(move || modal_commands::push(move || plain(more))))
}
fn sized(id: &'static str, size: ModalSize, count: usize) -> (&'static str, Box<dyn Fn()>) {
    open(id, More { size, count, ..PLAIN })
}

fn sizes() -> Node {
    page(vec![
        sized("small", ModalSize::Small, 3),
        sized("medium", ModalSize::Medium, 3),
        sized("large", ModalSize::Large, 3),
        sized("xlarge", ModalSize::Xlarge, 3),
        sized("fullscreen", ModalSize::Fullscreen, 3),
        open("own", More { is_own: true, ..PLAIN }),
    ])
}
fn closing() -> Node {
    page(vec![
        open("plain", PLAIN),
        open("told", More { on_close: true, ..PLAIN }),
        open("animated", More { on_complete: true, ..PLAIN }),
        open("forgetful", More { forgetful: true, ..PLAIN }),
    ])
}
fn keyboard() -> Node {
    let none = || jsx! { <modal::Root><modal::Header title="Nothing here" hideCloseButton /><modal::Content><p>"Text"</p></modal::Content></modal::Root> };
    page(vec![open("plain", PLAIN), ("none", Box::new(move || modal_commands::push(none)))])
}
fn scrolling() -> Node {
    let long = |id, size| open(id, More { size, count: 60, preset: ModalTransitionPreset::Instant, ..PLAIN });
    page(vec![long("long", ModalSize::Medium), long("small", ModalSize::Small), long("fullscreen", ModalSize::Fullscreen)])
}
fn presets() -> Node {
    let slot = || jsx! { <div id="slot" style={style! { "position" => "absolute", "inset" => 0, "background" => "linear-gradient(navy, teal)" }} /> };
    page(vec![
        open("instant", More { preset: ModalTransitionPreset::Instant, ..PLAIN }),
        open("quick", More { preset: ModalTransitionPreset::Quick, tone: ModalBackdropTone::Strong, ..PLAIN }),
        open("slide", More { preset: ModalTransitionPreset::ProfileSlide, ..PLAIN }),
        open("slot", More { slot, ..PLAIN }),
    ])
}

#[component]
fn Initial() -> Node {
    let second = use_ref(|| None::<HtmlElement>);
    jsx! {
        <modal::Root initialFocusRef={ElementRef::from(second)}>
            <modal::ScreenReaderLabel text="Only heard" />
            <modal::InsetCloseButton onClick={|| log("inset")} />
            <modal::Content noPadding className="content"><input id="a" /><input id="b" ref={second} /></modal::Content>
            <modal::FormFooter stretchButtons className="foot"><Button>"One"</Button><Button>"Two"</Button></modal::FormFooter>
        </modal::Root>
    }
}
#[component]
fn Parts() -> Node {
    jsx! {
        <modal::Root size={ModalSize::Small}>
            <modal::Header title={jsx! { <b>"Dark"</b> }} dark icon={jsx! { <CrownIcon size={20} /> }} id="heading" onClose={|| log("header close")} data-flx="mine">
                <div id="below">"Below the title"</div>
            </modal::Header>
            <modal::ScreenReaderLabel text="And heard" id="heard" />
            <modal::Content><modal::ContentLayout className="x" data-flx="layout"><modal::Description className="y">"Text"</modal::Description><modal::InputGroup className="z">"In"</modal::InputGroup></modal::ContentLayout></modal::Content>
            <modal::Footer stretchButtons className="foot"><Button>"One"</Button><Button>"Two"</Button></modal::Footer>
        </modal::Root>
    }
}
fn parts() -> Node {
    let label = || jsx! { <modal::Root><modal::ScreenReaderLabel text="x" /><modal::InsetCloseButton ariaLabel="Away" className="own" disabled /></modal::Root> };
    page(vec![
        ("initial", Box::new(|| modal_commands::push(|| jsx! { <Initial /> }))),
        ("parts", Box::new(|| modal_commands::push(|| jsx! { <Parts /> }))),
        ("label", Box::new(move || modal_commands::push(label))),
    ])
}

fn button(id: String, run: impl Fn() + 'static) -> Node {
    jsx! { <button type="button" id={id.clone()} onClick={run}>{id}</button> }
}
#[component]
fn Nested(level: u32) -> Node {
    jsx! {
        <modal::Root size={if level % 2 == 1 { ModalSize::Medium } else { ModalSize::Small }}>
            <modal::Header title={format!("Level {level}")} />
            <modal::Content>{button(format!("more-{level}"), move || modal_commands::push(move || jsx! { <Nested level={level + 1} /> }))}</modal::Content>
            <modal::Footer><Button id={format!("all-{level}")} onClick={modal_commands::pop_all}>"Close all"</Button></modal::Footer>
        </modal::Root>
    }
}

fn settings(name: &'static str, kind: ModalType, title: &'static str) {
    let render: ModalRender = modal(move || {
        let what = jsx! { <>
            {button(format!("over-{name}"), || modal_commands::push(|| plain(More { size: ModalSize::Small, ..PLAIN })))}
            {button(format!("again-{name}"), move || settings(name, kind, "Another"))}
            {button(format!("channel-{name}"), || settings("channel-settings", ModalType::ChannelSettings, "Channel"))}
        </> };
        usual(More { size: ModalSize::Fullscreen, count: 1, ..PLAIN }, title, what)
    });
    modal_commands::push(render.of_type(kind));
}
fn background() -> Node {
    page(vec![
        ("user", Box::new(|| settings("user-settings", ModalType::UserSettings, "User"))),
        ("pop", Box::new(|| modal_commands::pop_by_modal_type(ModalType::UserSettings))),
    ])
}

fn counted(name: &'static str) -> Node {
    jsx! { <Counted name={name} /> }
}
fn log_top() {
    log((modal_commands::top_modal_key().as_deref() == Some("mine")).to_string());
}
#[component]
fn Counted(name: &'static str) -> Node {
    let count = use_state(|| 0);
    jsx! {
        <modal::Root><modal::Header title={format!("{name} {}", count.get())} /><modal::Content>
            {b("count", move || count.set(count.get() + 1))}
            {b("b-other", || modal_commands::push(|| jsx! { <Other /> }))}
            {b("b-keyed", || modal_commands::push_with_key(|| counted("new"), "mine"))}
            {b("b-update", || modal_commands::update("mine", |_| modal(|| counted("updated"))))}
            {b("b-by-type", modal_commands::pop_by_type::<Counted>)}
            {b("b-all-by-type", modal_commands::pop_all_by_type::<Counted>)}
            {b("b-key", || modal_commands::pop_with_key("mine"))}
            {b("b-top", log_top)}
        </modal::Content></modal::Root>
    }
}
#[component]
fn Other() -> Node {
    jsx! {
        <modal::Root><modal::Header title="Other" /><modal::Content>
            {b("o-counted", || modal_commands::push(|| counted("again")))}
            {b("o-by-type", modal_commands::pop_by_type::<Counted>)}
            {b("o-all-by-type", modal_commands::pop_all_by_type::<Counted>)}
            {b("o-key", || modal_commands::pop_with_key("mine"))}
            {b("o-top", log_top)}
        </modal::Content></modal::Root>
    }
}

fn alone() -> Node {
    let shown = use_state(|| false);
    start();
    jsx! { <>
        {b("show", move || shown.set(true))}
        {shown.get().then(|| jsx! {
            <modal::Root onClose={move || { log("close"); shown.set(false) }}><modal::Header title="By itself" /><modal::Content><input id="in" /></modal::Content></modal::Root>
        })}
    </> }
}
fn resizing() -> Node {
    use_effect((), || || set_live_resizing(false));
    let pinned = || jsx! {
        <modal::Root size={ModalSize::Small}><modal::Header title="Pinned" /><modal::Content>
            {b("start", || set_live_resizing(true))}{b("stop", || set_live_resizing(false))}
        </modal::Content></modal::Root>
    };
    page(vec![("open", Box::new(move || modal_commands::push(pinned)))])
}
