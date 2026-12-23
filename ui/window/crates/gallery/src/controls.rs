// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use icons::PlusIcon;
use ui::components::copy_button::CopyButton;
use ui::components::focus_ring_wrapper::FocusRingWrapper;
use ui::components::pagination::Pagination;
use ui::components::spinner::{Spinner, SpinnerSize};
use ui::emoji_tooltip::EmojiTooltipContent;
use ui::keybind_hint::{KeyCombo, KeybindHint, TooltipWithKeybind};
use ui::segmented_tabs::{SegmentedTab, SegmentedTabs, Semantics};
use ui::tabs::{TabItem, Tabs};
use ui::timeline_list::{TimelineList, TimelineListItem};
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
