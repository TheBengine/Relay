// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use icons::{BellIcon, PencilIcon, TrashIcon};
use ui::action_menu::items::{
    build_search_provider_sheet_items, get_search_provider_menu_state, SearchProviderContextMenuItems,
    SearchProviderMenuEngine,
};
use ui::action_menu::{
    menu_group, use_context_menu_trigger, CheckboxItem, ContextMenu, DataMenuRenderer, MenuEntry, MenuGroup,
    MenuGroupLabel, MenuGroups, MenuItem, MenuItemPrimitive, MenuItemRadio, MenuItemSlider, SubMenu,
};
use ui::commands::context_menu_commands as commands;
use ui::state::context_menu::ContextMenuConfig;
use view::prelude::*;

pub const SCENES: &[Scene] = &[
    ("menus/plain", || page(plain)),
    ("menus/dismiss", || page(plain)),
    ("menus/keys", || page(keys)),
    ("menus/groups", || page(groups)),
    ("menus/ticks", || page(|| jsx! { <Ticks /> })),
    ("menus/ticks-keys", || page(|| jsx! { <Ticks /> })),
    ("menus/nested-mouse", || page(nested)),
    ("menus/nested-triangle", || page(nested)),
    ("menus/nested-keys", || page(nested)),
    ("menus/nested-escape", || page(nested)),
    ("menus/nested-edges", || page(nested)),
    ("menus/nested-click", || page(nested)),
    ("menus/edges", || page(groups)),
    ("menus/long", || page(long)),
    ("menus/long-submenu", || page(|| jsx! { <MenuGroup><SubMenu label="Forward to">{long()}</SubMenu></MenuGroup> })),
    ("menus/commands", || jsx! { <Commands /> }),
    ("menus/commands-keys", || jsx! { <Commands /> }),
    ("menus/tracking", || jsx! { <Moving /> }),
    ("menus/data", || page(|| jsx! { <Data /> })),
    ("menus/search", || page(search)),
    ("menus/icons", all_icons),
    ("menus/sliders", || page(|| jsx! { <Sliders /> })),
];

pub fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        ui::state::layer_manager().init();
        ui::overlay::dismiss_guard::install();
    });
}

fn closing(text: &'static str) -> ContextMenuConfig {
    ContextMenuConfig { on_close: Some(Callback::new(move |()| log(text))), ..ContextMenuConfig::default() }
}

/// A place to click with the right button, and the menu layer of the window.
fn page(menu: fn() -> Node) -> Node {
    start();
    let open = move |e: MouseEvent| commands::open_from_event(&e, menu, closing("closed"));
    jsx! { <>
        <button id="before" type="button">"Before"</button>
        <div id="area" tabIndex={0} style={style! { "width" => "852px", "height" => "540px", "background" => "#223" }} onContextMenu={open} />
        <ContextMenu />
    </> }
}

fn plain() -> Node {
    jsx! {
        <MenuGroup>
            <MenuItem onClick={|| log("open")}>"Open"</MenuItem>
            <MenuItem onClick={|e: MouseEvent| log(format!("edit {} {}", e.shift_key(), e.type_()))}>"Edit"</MenuItem>
            <MenuItem onClick={|| log("stay")} closeOnSelect={false}>"Stay open"</MenuItem>
        </MenuGroup>
    }
}

fn keys() -> Node {
    jsx! { <>
        <MenuGroup>
            <MenuItem disabled>"Away"</MenuItem>
            <MenuItem onClick={|| log("bold")}>"Bold"</MenuItem>
            <MenuItem onClick={|| log("blue")}>"Blue"</MenuItem>
            <MenuItem onClick={|| log("blue sky")}>"Blue sky"</MenuItem>
            <MenuItem disabled onClick={|| log("off")}>"Cut"</MenuItem>
        </MenuGroup>
        <MenuGroup>
            <MenuItem onClick={|| log("delete")}>"Delete"</MenuItem>
            <MenuItem onClick={|| log("quote")} shortcut="q" closeOnSelect={false}>"Mention"</MenuItem>
        </MenuGroup>
    </> }
}

fn groups() -> Node {
    jsx! { <>
        <MenuGroup>
            <MenuGroupLabel>"Channel"</MenuGroupLabel>
            <MenuItem icon={jsx!(<PencilIcon size={18} />)} onClick={|| log("rename")}>"Rename"</MenuItem>
            <MenuItem icon={jsx!(<BellIcon size={18} />)} hint="Until you turn it back on" onClick={|| log("mute")}>"Mute"</MenuItem>
            <MenuItem icon={jsx!(<BellIcon size={18} />)} disabled onClick={|| log("off")}>"Not now"</MenuItem>
        </MenuGroup>
        <MenuGroup>{None::<Node>}</MenuGroup>
        <MenuGroup>
            <MenuItem shortcut="c">"Copy text"</MenuItem>
            <MenuItemPrimitive label="Own label" className="mine" danger />
        </MenuGroup>
        <MenuGroup>
            <MenuItem icon={jsx!(<TrashIcon size={18} />)} danger onClick={|| log("delete")}>"Delete channel"</MenuItem>
            <MenuItem danger disabled hint="Only the owner can">"Delete all"</MenuItem>
        </MenuGroup>
    </> }
}

#[component]
fn Ticks() -> Node {
    let (on, sound, pick) = (use_state(|| true), use_state(|| false), use_state(|| "all"));
    jsx! { <>
        <MenuGroup>
            <CheckboxItem checked={on.get()} onCheckedChange={move |v: bool| { log(format!("on {v}")); on.set(v) }}>"Show names"</CheckboxItem>
            <CheckboxItem label="Sound" checked={sound.get()} danger onCheckedChange={move |v: bool| { log(format!("sound {v}")); sound.set(v) }} />
            <CheckboxItem checked disabled onCheckedChange={|_: bool| log("off")}>"Fixed"</CheckboxItem>
            <CheckboxItem checked={false} closeOnChange onCheckedChange={|v: bool| log(format!("last {v}"))}>"Close after"</CheckboxItem>
        </MenuGroup>
        <MenuGroups>
            <MenuGroup>
                {["all", "mentions", "none"].map(|v| jsx! {
                    <MenuItemRadio key={v} selected={pick.get() == v} onSelect={move || { log(v); pick.set(v) }}>{v}</MenuItemRadio>
                }).to_vec()}
                <MenuItemRadio selected={false} disabled label="Not this" onSelect={|| log("off")} />
                <MenuItemRadio selected={false} icon={jsx!(<BellIcon size={16} />)} closeOnSelect onSelect={|| log("bell")}>"Bell"</MenuItemRadio>
            </MenuGroup>
            <p>"Left out"</p>
        </MenuGroups>
    </> }
}

fn nested() -> Node {
    let more = || jsx! {
        <MenuGroup>
            <MenuItem onClick={|| log("attic")}>"Attic"</MenuItem>
            <MenuItem onClick={|| log("cellar")}>"Cellar"</MenuItem>
        </MenuGroup>
    };
    jsx! {
        <MenuGroup>
            <MenuItem onClick={|| log("first")}>"First"</MenuItem>
            <SubMenu label="Invite to" hint="A community">
                <MenuGroup>
                    <MenuItem onClick={|| log("garden")}>"Garden"</MenuItem>
                    <MenuItem onClick={|| log("office")}>"Office"</MenuItem>
                    <SubMenu label="More" render={more} />
                </MenuGroup>
            </SubMenu>
            <SubMenu label="Mute" onTriggerSelect={|| log("mute")} danger>
                <MenuItem onClick={|| log("hour")}>"For an hour"</MenuItem>
            </SubMenu>
            <SubMenu label="Closed" disabled><MenuItem>"Never seen"</MenuItem></SubMenu>
            <MenuItem onClick={|| log("last")}>"Last"</MenuItem>
        </MenuGroup>
    }
}

fn long() -> Node {
    let rows = (0..40).map(|i| jsx! { <MenuItem key={i} onClick={move || log(format!("{i}"))}>{format!("Row {i} of a long menu")}</MenuItem> });
    jsx! { <MenuGroup>{rows.collect::<Vec<_>>()}</MenuGroup> }
}

#[component]
fn Commands() -> Node {
    start();
    let own = use_context_menu_trigger();
    let point = || {
        let pressed = Callback::new(|_: MouseEvent| { log("backdrop"); true });
        commands::open_at_point(300.0, 300.0, plain, ContextMenuConfig { keep_focus: true, on_backdrop_mouse_down: Some(pressed), ..Default::default() });
    };
    let centre = |e: MouseEvent| commands::open_for_element(&e.current::<HtmlElement>(), plain, None, closing("centre closed"));
    jsx! { <>
        <button id="own" type="button" className={if own.is_open() { "open" } else { "" }}
            onClick={move |e: MouseEvent| commands::open_from_event(&e, plain, own.with_tracking(Default::default()))}>"Own"</button>
        <div style={style! { "display" => "flex", "gap" => "100px", "margin" => "200px 250px 0px" }}>
            <button id="below" type="button" onClick={|e: MouseEvent| commands::open_from_element_bottom_right(&e, plain, Default::default())}>"Below"</button>
            <button id="above-right" type="button" onClick={|e: MouseEvent| commands::open_above_element_bottom_right(&e, plain, None, Default::default())}>"Above"</button>
            <button id="above-left" type="button" onClick={|e: MouseEvent| commands::open_above_element_bottom_left(&e, plain, Some(20.0), Default::default())}>"Above"</button>
            <button id="beside" type="button" onClick={|e: MouseEvent| commands::open_from_element_left_start(&e, plain, None, Default::default())}>"Beside"</button>
        </div>
        <button id="centre" type="button" onClick={centre}>"Centre"</button>
        <button id="point" type="button" onClick={point}>"Point"</button>
        <button id="soon" type="button" onClick={|| view::set_timeout(700, commands::close)}>"Soon"</button>
        <ContextMenu />
    </> }
}

#[component]
fn Moving() -> Node {
    start();
    let x = use_state(|| 20);
    let open = move |e: MouseEvent| {
        commands::open_from_element_bottom_right(&e, plain, Default::default());
        view::set_timeout(300, move || x.set(260));
    };
    jsx! { <>
        <button id="track" type="button" style={style! { "position" => "absolute", "left" => px(x.get()), "top" => "100px" }} onClick={open}>"Follow me"</button>
        <ContextMenu />
    </> }
}

#[component]
fn Data() -> Node {
    let (on, size) = (use_state(|| false), use_state(|| "small"));
    let groups = vec![
        menu_group![
            MenuEntry::action("Edit", || log("edit")).icon(jsx!(<PencilIcon size={18} />)),
            MenuEntry::action("Hidden", || log("hidden")),
            Some(MenuEntry::action("With a hint", || log("hint")).hint("More about it")),
            MenuEntry::action("Not now", || log("off")).disabled(true),
        ],
        menu_group![MenuEntry::action("Hidden too", || {})],
        menu_group![
            MenuEntry::checkbox("Compact", on.get(), move |v| { log(format!("compact {v}")); on.set(v) }),
            MenuEntry::radio("Small", size.get() == "small", move || size.set("small")),
            MenuEntry::radio("Large", size.get() == "large", move || size.set("large")),
            MenuEntry::submenu("Move to", menu_group![
                MenuEntry::action("Top", || log("top")),
                MenuEntry::action("Hidden", || log("hidden")),
                MenuEntry::submenu("Folder", menu_group![MenuEntry::action("One", || log("one"))]),
            ]).on_select(|| log("move")),
        ],
        menu_group![MenuEntry::action("Delete", || log("delete")).icon(jsx!(<TrashIcon size={18} />)).danger()],
    ];
    jsx! { <DataMenuRenderer excludeLabels={vec!["Hidden".into(), "Hidden too".into()]} groups={groups} /> }
}

fn search() -> Node {
    let engines = [("a", "Alpha"), ("b", "Beta"), ("c", "Gamma")]
        .map(|(id, name)| SearchProviderMenuEngine { id: id.into(), name: name.into() });
    let state = |default| get_search_provider_menu_state(engines.to_vec(), default, engines[1..].to_vec());
    let (some, none) = (state(engines.first().cloned()), state(None));
    let icon = || jsx!(<PencilIcon size={20} />);
    let usual = Callback::new(|()| log("default"));
    let with = Callback::new(|engine: SearchProviderMenuEngine| log(engine.id.to_string()));
    let table = |state| build_search_provider_sheet_items(state, "Search the web".into(), icon(), usual.clone(), with.clone());
    let table = vec![menu_group![table(&some), table(&none)]];
    let item = |state| jsx! {
        <SearchProviderContextMenuItems state={state} defaultLabel="Search the web" icon={icon()} onDefaultSearch={usual.clone()} onSearchWithEngine={with.clone()} />
    };
    jsx! { <>
        <MenuGroup>{item(some)}</MenuGroup>
        <MenuGroup>{item(none)}</MenuGroup>
        <DataMenuRenderer groups={table} />
    </> }
}

#[component]
fn Sliders() -> Node {
    let volume = use_state(|| 80.0);
    jsx! { <>
        <MenuGroup><MenuItem>"Mute"</MenuItem></MenuGroup>
        <MenuGroup>
            <MenuItemSlider label="Volume" value={volume.get()} minValue={0.0} maxValue={200.0} onChange={move |v: f64| { log(format!("volume {v}")); volume.set(v) }} />
            <MenuItemSlider label="Size" value={3.0} minValue={1.0} maxValue={5.0} step={2.0} onFormat={|v: f64| Str::from(format!("{v} of 5"))} onChange={|v: f64| log(format!("size {v}"))} />
            <MenuItemSlider label="Fixed" value={50.0} disabled onChange={|_: f64| log("off")} />
        </MenuGroup>
    </> }
}

/// In the order of their names, plain and with everything one can ask of them.
fn all_icons() -> Node {
    use ui::action_menu::context_menu_icons::*;
    macro_rules! each {
        ($($name:ident),* $(,)?) => { jsx! { <>
            $(<$name key={stringify!($name)} />)*
            <EditIcon size={20} weight={icons::Weight::Bold} /><DeleteIcon size={20} weight={icons::Weight::Bold} className="mine" />
            <SearchIcon size={24} weight={icons::Weight::Thin} className="mine" /><NextIcon className="mine" />
            <BookmarkIcon filled /><FavoriteIcon filled /><CollapseCategoryIcon collapsed />
        </> } };
    }
    each![
        AcceptFriendRequestIcon, AddNoteIcon, AddReactionIcon, BanMemberIcon, BlockUserIcon, BookmarkIcon,
        BulkTurnOffCameraIcon, CameraOffIcon, CameraOnIcon, CancelFriendRequestIcon, ChangeNicknameIcon,
        ChangeStreamIcon, CheckIcon, ChevronRightIcon, CloseDMIcon, CloseIcon, CollapseCategoryIcon,
        CollapseChevronIcon, CollapseIcon, CopyIcon, CopyIdIcon, CopyLinkIcon, CopyMediaIcon, CopyMessageTextIcon,
        CopyTextIcon, CreateCategoryIcon, CreateChannelIcon, CreateIcon, DeafenIcon, DebugChannelIcon, DebugIcon,
        DebugMessageIcon, DeleteIcon, DisconnectCallIcon, DisconnectIcon, DownloadMediaIcon, EditGroupIcon, EditIcon,
        EditMessageIcon, EditProfileIcon, EditSimpleIcon, EndPollIcon, ExpandChevronIcon, ExpandIcon, FavoriteIcon,
        FilterIcon, FocusIcon, ForwardIcon, GridViewIcon, GroupInvitesIcon, GuildDeafenIcon, GuildMuteIcon, HideIcon,
        IgnoreFriendRequestIcon, InputDeviceIcon, InviteIcon, InviteToCommunityIcon, InvitesIcon, KickMemberIcon,
        LeaveIcon, LoadingIcon, LocalDisableVideoIcon, LocalMuteIcon, MarkAsReadIcon, MarkAsUnreadIcon, MembersIcon,
        MentionUserIcon, MessageUserIcon, MicrophoneOffIcon, MicrophoneOnIcon, MoreIcon, MoreOptionsVerticalIcon,
        MuteIcon, NewGroupIcon, NextIcon, NotificationSettingsIcon, OpenInCommunityIcon, OpenLinkIcon,
        OpenMediaLinkIcon, OutputDeviceIcon, OwnerCrownIcon, PinIcon, PopOutIcon, PreviousIcon, PrivacySettingsIcon,
        RemoveAllReactionsIcon, RemoveFriendIcon, RemoveFromFavoritesIcon, RemoveFromGroupIcon, ReplyIcon,
        ReportMessageIcon, RetryIcon, RevokeBanIcon, RingIcon, SearchIcon, SelfDeafenIcon, SelfMuteIcon,
        SendFriendRequestIcon, SendInviteToCommunityIcon, SettingsIcon, SortIcon, SpeakMessageIcon, StopRingingIcon,
        StopSpeakingIcon, SuppressEmbedsIcon, TimeoutIcon, TransferOwnershipIcon, TranslateIcon, TurnOffCameraIcon,
        TurnOffStreamIcon, UndeafenIcon, UnfocusIcon, UserFilterIcon, VideoCallIcon, VideoSettingsIcon,
        ViewDetailsIcon, ViewProfileIcon, ViewReactionsIcon, VoiceCallIcon,
    ]
}
