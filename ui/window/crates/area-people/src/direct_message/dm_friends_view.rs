// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/DMFriendsView.tsx (without what the next start remembers of it)

use super::add_friend_view::AddFriendView;
use super::direct_message_list::{pending_count, MentionBadge};
use super::friends_list::{FriendsList, PendingFriendsView};
use crate::members::{use_document_title, ActiveNowSidebar};
use base::tr;
use css::DMFriendsView as styles;
use icons::{MagnifyingGlassIcon, UsersThreeIcon};
use state::friends_tab;
use state::relationship::friends_tab::FriendsTab;
use state::slots::{self, ChannelHeader};
use ui::components::form::Input;
use ui::tabs::tab_keyboard_navigation::{get_next_tab_index, get_tab_navigation_direction, TabListOrientation};
use ui::Scroller;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::scroller::{ScrollAxis, ScrollOverflow};
use view::prelude::*;
use wasm_bindgen::JsCast;

const TABS: [FriendsTab; 4] = [FriendsTab::Online, FriendsTab::All, FriendsTab::Pending, FriendsTab::Add];

fn name_of(tab: FriendsTab) -> &'static str {
    match tab {
        FriendsTab::Online => "online",
        FriendsTab::All => "all",
        FriendsTab::Pending => "pending",
        FriendsTab::Add => "add",
    }
}

type TabRefs = Ref<[Option<web::Element>; 4]>;

fn tab_button(index: usize, tab: FriendsTab, active: State<FriendsTab>, refs: TabRefs) -> Node {
    let is_selected = active.get() == tab;
    let is_primary = tab == FriendsTab::Add;
    let (label, data_flx) = match tab {
        FriendsTab::Online => (tr!("Online"), "channel.direct-message.dm-friends-view.tab-button.set-active-tab"),
        FriendsTab::All => (tr!("All"), "channel.direct-message.dm-friends-view.tab-button.set-active-tab--2"),
        FriendsTab::Pending => (tr!("Pending"), "channel.direct-message.dm-friends-view.tab-button.set-active-tab--3"),
        FriendsTab::Add => (tr!("Add friend"), "channel.direct-message.dm-friends-view.tab-button.set-active-tab--4"),
    };
    let on_key_down = move |event: KeyboardEvent| {
        let direction = get_tab_navigation_direction(&event.key(), TabListOrientation::Horizontal);
        let next = direction.and_then(|direction| get_next_tab_index(Some(index), TABS.len(), direction));
        let Some((next, tab)) = next.and_then(|next| Some((next, *TABS.get(next)?))) else { return };
        event.prevent_default();
        event.stop_propagation();
        active.set(tab);
        view::set_timeout(0, move || {
            if let Some(button) = refs.with(|refs| refs.get(next).cloned().flatten()).and_then(|button| button.dyn_into::<HtmlElement>().ok()) {
                let _ = button.focus();
            }
        });
    };
    let keep = Callback::new(move |element: Option<web::Element>| {
        refs.update(|refs| if let Some(place) = refs.get_mut(index) { *place = element });
    });
    let badge = if tab == FriendsTab::Pending { pending_count() } else { 0 };
    jsx! {
        <FocusRing key={name_of(tab)} within={true} offset={Offset::all(-2.0)}>
            <button
                ref={keep}
                id={format!("dm-friends-tab-{}", name_of(tab))}
                type="button"
                role="tab"
                aria-selected={is_selected}
                aria-controls={format!("dm-friends-panel-{}", name_of(tab))}
                tabIndex={if is_selected { 0 } else { -1 }}
                className={cx![styles::tabButton, (is_selected && !is_primary, styles::active), (is_primary, styles::primary)]}
                onClick={move || active.set(tab)}
                onKeyDown={on_key_down}
                data-flx={data_flx}
            >
                <div className={styles::tabContent} data-flx="channel.direct-message.dm-friends-view.tab-content">
                    {label}
                    <MentionBadge mentionCount={badge} />
                </div>
            </button>
        </FocusRing>
    }
}

fn header_content(active: State<FriendsTab>, refs: TabRefs) -> Node {
    let tabs: Vec<_> = TABS.into_iter().enumerate().map(|(index, tab)| tab_button(index, tab, active, refs)).collect();
    jsx! {
        <div className={styles::headerContent} data-flx="channel.direct-message.dm-friends-view.header-content">
            <div className={styles::titleSection} data-flx="channel.direct-message.dm-friends-view.title-section">
                <UsersThreeIcon weight="fill" className={styles::titleIcon} data-flx="channel.direct-message.dm-friends-view.title-icon" />
                <span className={styles::titleText} data-flx="channel.direct-message.dm-friends-view.title-text">{tr!("My friends")}</span>
            </div>
            <div className={styles::divider} data-flx="channel.direct-message.dm-friends-view.divider" />
            <div className={styles::tabsWrapper} data-flx="channel.direct-message.dm-friends-view.tabs-wrapper">
                <Scroller key="dm-friends-tabs-scroller" className={styles::tabsScroller} orientation={ScrollAxis::Horizontal}
                    overflow={ScrollOverflow::Auto} fade={false} data-flx="channel.direct-message.dm-friends-view.tabs-scroller">
                    <div className={styles::tabsInner} role="tablist" aria-label={tr!("Friends sections")}
                        data-flx="channel.direct-message.dm-friends-view.tabs-inner">
                        {tabs}
                    </div>
                </Scroller>
            </div>
        </div>
    }
}

#[component]
pub fn DMFriendsView() -> Node {
    let active = use_state(|| FriendsTab::Online);
    let refs: TabRefs = use_ref(Default::default);
    let search_query = use_state(Str::default);
    use_effect((), move || {
        if let Some(tab) = friends_tab().consume_tab() {
            active.set(tab);
        }
    });
    use_document_title(vec![tr!("My friends")]);
    let tab = active.get();
    let on_add = Callback::new(move |()| active.set(FriendsTab::Add));
    let content = match tab {
        FriendsTab::Add => jsx! { <AddFriendView /> },
        FriendsTab::Pending => jsx! { <PendingFriendsView searchQuery={search_query.get()} /> },
        FriendsTab::Online => jsx! { <FriendsList key="online" onAdd={on_add} showOnlineOnly={true} searchQuery={search_query.get()} /> },
        FriendsTab::All => jsx! { <FriendsList key="all" onAdd={on_add} showOnlineOnly={false} searchQuery={search_query.get()} /> },
    };
    let placeholder = match tab {
        FriendsTab::Online => tr!("Search online friends"),
        FriendsTab::Pending => tr!("Search pending requests"),
        FriendsTab::All | FriendsTab::Add => tr!("Search friends"),
    };
    let search_icon = jsx! {
        <MagnifyingGlassIcon weight="bold" className={styles::searchIcon} data-flx="channel.direct-message.dm-friends-view.search-icon" />
    };
    let header = slots::CHANNEL_HEADER.is_filled().then(|| {
        slots::CHANNEL_HEADER.call(ChannelHeader { left: header_content(active, refs), hide_pins: true, ..Default::default() })
    });
    let name = name_of(tab);
    jsx! {
        <div className={styles::container} data-flx="channel.direct-message.dm-friends-view.container">
            <div className={styles::mainColumn} data-jump-section="messages" data-flx="channel.direct-message.dm-friends-view.main-column">
                {header.unwrap_or_else(|| header_content(active, refs))}
                <div className={styles::content} data-flx="channel.direct-message.dm-friends-view.content">
                    {(tab != FriendsTab::Add).then(|| jsx! {
                        <div className={styles::searchWrapper} data-flx="channel.direct-message.dm-friends-view.search-wrapper">
                            <Input
                                value={search_query.get()}
                                onChange={move |event: AnyEvent| search_query.set(event.value().into())}
                                placeholder={placeholder.clone()}
                                aria-label={placeholder}
                                spellCheck={false}
                                autoComplete="off"
                                leftIcon={search_icon}
                                data-flx="channel.direct-message.dm-friends-view.input.set-search-query"
                            />
                        </div>
                    })}
                    <div id={format!("dm-friends-panel-{name}")} className={styles::tabBody} role="tabpanel"
                        aria-labelledby={format!("dm-friends-tab-{name}")} data-flx="channel.direct-message.dm-friends-view.tab-body">
                        {content}
                    </div>
                </div>
            </div>
            <ActiveNowSidebar />
        </div>
    }
}
