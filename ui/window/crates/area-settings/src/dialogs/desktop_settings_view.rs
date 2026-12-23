// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/components/DesktopSettingsView.tsx

// Without what stands behind addresses that Relay does not have: "What's new", "Submit feedback", "Donate".

use super::all_settings_renderer::AllSettingsRenderer;
use super::client_info::ClientInfo;
use super::settings_status_badge::SettingsStatusBadge;
use crate::user::status_aware_avatar::StatusAwareAvatar;
use base::{texts, tr};
use css::{DesktopSettingsView as styles, DirectionalIcons, UserSettingsModal as user_settings_styles};
use icons::{ArrowLeftIcon, ArrowRightIcon, PencilIcon, SignOutIcon, Weight};
use state::user::settings_utils::advanced_settings_categories::{
    advanced_settings_tag_label, get_advanced_settings_category_section_id, get_advanced_settings_tags,
};
use state::user::settings_utils::settings_constants::{GroupedTabs, SettingsTab};
use state::user::settings_utils::settings_metadata::is_settings_item_new;
use state::user::settings_utils::settings_navigation_groups::{is_hidden_in_primary_nav, PROFILE_SETTINGS_TAB};
use state::user::settings_utils::settings_section_registry::get_sections_for_tab;
use state::user::settings_utils::settings_tab_components::{get_settings_tab_component, SettingsTabPage};
use state::user::settings_utils::settings_tab_filters::filter_settings_tabs_by_query;
use state::user::settings_utils::Tab;
use state::{runtime_config, slots, user_settings, users};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::components::{SettingsModalHeader, SettingsSearch};
use ui::dialogs::shared::scroll_spy::{provide_scroll_spy, use_scroll_spy, use_scroll_spy_context};
use ui::dialogs::shared::settings_modal_layout::*;
use ui::dialogs::shared::settings_modal_layout_utils::SettingsTreeApi;
use ui::motion::{self, AnimatePresence, Transition};
use ui::state::{settings_sidebar, unsaved_changes};
use ui::state::unsaved_changes::use_unsaved_changes_flash;
use ui::{Button, ButtonVariant, Trans};
use ui_base::accessibility::accessibility;
use ui_base::target;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// A part of a tab, below it in the menu.
#[derive(Clone, PartialEq)]
struct SidebarSection {
    id: Str,
    label: &'static str,
    is_new: bool,
}

fn sidebar_sections(tab: Tab, user_created_at: Option<f64>) -> Vec<SidebarSection> {
    let now = base::time::now();
    if tab == "advanced_settings" {
        let section = |tag| SidebarSection {
            id: get_advanced_settings_category_section_id(tag).into(),
            label: advanced_settings_tag_label(tag),
            is_new: false,
        };
        return get_advanced_settings_tags(now, user_created_at).into_iter().map(section).collect();
    }
    let sections = get_sections_for_tab(tab).into_iter();
    sections
        .map(|section| SidebarSection {
            id: section.id.into(),
            label: section.label,
            is_new: is_settings_item_new(section.added_at, now, user_created_at),
        })
        .collect()
}

fn sections_group_id(tab: Tab) -> Str {
    format!("settings-tab-sections-{tab}").into()
}

#[component]
fn SidebarSections(tab: Tab, tab_id: Str, sections: Vec<SidebarSection>, is_selected_tab: bool, expanded: bool) -> Node {
    let spy = use_scroll_spy_context();
    let active = spy.as_ref().filter(|_| is_selected_tab).and_then(|spy| spy.active_section_id());
    let active_index = sections.iter().position(|section| active.as_ref() == Some(&section.id));
    jsx! {
        <SettingsModalSidebarSubItems expanded={expanded} groupId={sections_group_id(tab)} labelledBy={tab_id} activeIndex={active_index}>
            {sections.into_iter().enumerate().map(|(at, SidebarSection { id, label, is_new })| {
                let go = with!((spy, id) move || match spy.as_ref().filter(|_| is_selected_tab) {
                    Some(spy) => { spy.scroll_to_section(&id); }
                    None => slots::SELECT_USER_SETTINGS_TAB.call((tab, Some(id.clone()))),
                });
                let label = jsx! {
                    <span className={styles::sectionLabelWithBadge} data-flx="app.desktop-settings-view.section-label-with-badge">
                        <span data-flx="app.desktop-settings-view.section-label">{label}</span>
                        {is_new.then(|| jsx! { <SettingsStatusBadge isNew /> })}
                    </span>
                };
                jsx! {
                    <SettingsModalSidebarSubItem key={id.clone()} label={label} sectionId={id.clone()} isActive={active_index == Some(at)} onClick={go} />
                }
            }).collect::<Vec<_>>()}
        </SettingsModalSidebarSubItems>
    }
}

/// Goes to the part that was asked for as soon as the page has it.
#[component]
fn PendingSectionScroller(section: Option<Str>, on_consumed: Callback) -> Node {
    let spy = use_scroll_spy_context();
    use_effect((section.clone(), spy.clone()), move || {
        let (section, spy) = (section?, spy?);
        Some(Frame::next(move |_| {
            if spy.scroll_to_section(&section) {
                on_consumed.run();
            }
        }))
    });
    Node::Empty
}

/// The own person above the menu; a click opens the profile.
#[component]
fn UserProfileButton(selected: bool, on_click: Callback) -> Node {
    use user_settings_styles as styles;
    let user = users().current_user();
    let name = user.as_ref().map(|user| user.display_name());
    jsx! {
        <button type="button" className={cx![styles::userProfile, (selected, styles::userProfileSelected)]} onClick={move || on_click.run()}
            data-flx="app.desktop-settings-view.user-profile.profile-tab-select">
            <div className={styles::userProfileInfo} data-flx="app.desktop-settings-view.div--3">
                {user.map(|user| jsx! { <StatusAwareAvatar size={40.0} user={user} /> })}
                <div className={styles::userProfileText} data-flx="app.desktop-settings-view.user-profile-text">
                    <div className={styles::userProfileName} data-flx="app.desktop-settings-view.div--4">{name}</div>
                    <div className={styles::userProfileHint} data-flx="app.desktop-settings-view.user-profile-hint">
                        <PencilIcon size={rem_from_px(12.0)} weight={Weight::Bold} className={styles::userProfileHintIcon}
                            data-flx="app.desktop-settings-view.user-profile-hint-icon" />
                        <span className={styles::userProfileHintText} data-flx="app.desktop-settings-view.user-profile-hint-text">
                            <Trans>"Edit your profile"</Trans>
                        </span>
                    </div>
                </div>
            </div>
        </button>
    }
}

/// The version, and the pages of the server's rules where it has any.
#[component]
fn SidebarFooter() -> Node {
    let link = |url: Option<Str>, name: &'static str, data_flx: &'static str| {
        url.map(|url| jsx! {
            <a href={url} target="_blank" rel="noopener noreferrer" className={styles::legalLink} data-flx={data_flx}><Trans>{name}</Trans></a>
        })
    };
    let terms = link(runtime_config().terms_url(), "Terms of service", "app.desktop-settings-view.legal-link");
    let privacy = link(runtime_config().privacy_url(), "Privacy policy", "app.desktop-settings-view.legal-link--2");
    jsx! {
        <SettingsModalSidebarFooter>
            <div className={styles::footerContent} data-flx="app.desktop-settings-view.footer-content">
                <ClientInfo />
                {(terms.is_some() || privacy.is_some()).then(|| jsx! {
                    <div className={styles::legalLinks} data-flx="app.desktop-settings-view.legal-links">{terms}{privacy}</div>
                })}
                <div className={styles::footerSpacer} data-flx="app.desktop-settings-view.footer-spacer" />
            </div>
        </SettingsModalSidebarFooter>
    }
}

/// `pending_section`: the part to go to; emptied once it is there.
#[component]
pub fn DesktopSettingsView(
    grouped_settings_tabs: GroupedTabs,
    current_tab: Option<SettingsTab>,
    selected_tab: Tab,
    on_tab_select: Callback<Tab>,
    initial_guild_id: Option<base::Id>,
    initial_subtab: Option<Str>,
    pending_section: State<Option<Str>>,
) -> Node {
    let user_created_at = users().current_user().map(|user| user.created_at());
    let still = accessibility().use_reduced_motion();
    let content = use_ref(|| None::<HtmlElement>);
    let scroll_container = use_state(|| None::<HtmlElement>);
    let sections = sidebar_sections(selected_tab, user_created_at);
    let has_sections = sections.len() > 1;
    let active_expandable_tab = has_sections.then_some(selected_tab);
    let expanded_tab = use_state(|| active_expandable_tab.map(Str::Static));
    use_layout_effect(active_expandable_tab, move || expanded_tab.set(active_expandable_tab.map(Str::Static)));
    let initial_pending_section = use_state(|| initial_subtab.clone());
    use_effect(initial_subtab.clone(), with!((initial_subtab) move || initial_pending_section.set(initial_subtab)));

    let search_query = use_state(Str::default);
    let debounced_search_query = use_state(Str::default);
    use_effect(search_query.get(), move || {
        let query = search_query.get();
        if query.trim().is_empty() {
            debounced_search_query.set(Str::default());
            return None;
        }
        Some(Timer::after(300, move || debounced_search_query.set(query)))
    });
    let query = debounced_search_query.get();
    let is_search_active = !query.trim().is_empty();
    let (filtered_grouped_tabs, search_results) = filter_settings_tabs_by_query(&grouped_settings_tabs, &query);
    let nothing_found = is_search_active && filtered_grouped_tabs.is_empty();

    let flash = use_unsaved_changes_flash(Some(selected_tab));
    let leaves = move || !unsaved_changes().check(selected_tab);
    let tab_select = Callback::new(move |tab: Tab| {
        if leaves() {
            on_tab_select.call(tab);
            search_query.set(Str::default());
        }
    });
    let focus_content_panel = move || {
        if let Some(content) = content.get() {
            let _ = content.focus();
        }
    };

    let faded = || target! { "opacity" => if still { 1 } else { 0 } };
    let shown = || target! { "opacity" => 1 };
    let transition = || if still { Transition::none() } else { Transition::tween(0.2).ease(motion::Ease::EaseOut) };
    let use_override = settings_sidebar().use_override();
    let has_override = settings_sidebar().has_override();
    let privacy_setup_pending = user_settings().is_privacy_setup_pending();

    let footer = jsx! {
        <AnimatePresence>
            {(!use_override).then(|| jsx! {
                <motion::Div key="footer" initial={faded()} animate={shown()} exit={faded()} transition={transition()} data-flx="app.desktop-settings-view.div">
                    <SidebarFooter />
                </motion::Div>
            })}
        </AnimatePresence>
    };
    let header = jsx! {
        <>
            <div className={styles::searchContainer} data-flx="app.desktop-settings-view.search-container">
                <SettingsSearch value={search_query.get()} onChange={move |query: Str| search_query.set(query)} className={styles::fullWidth} />
            </div>
            <UserProfileButton selected={selected_tab == PROFILE_SETTINGS_TAB} onClick={with!((tab_select) move || tab_select.call(PROFILE_SETTINGS_TAB))} />
        </>
    };
    let tab_node = |tab: SettingsTab| {
        let kind = tab.kind;
        let tab_id = Str::from(format!("settings-tab-{kind}"));
        let is_selected = kind == selected_tab;
        let sections = sidebar_sections(kind, user_created_at);
        let has_sections = sections.len() > 1;
        let label = jsx! {
            <div className={styles::tabLabel} data-flx="app.desktop-settings-view.tab-label">
                <span data-flx="app.desktop-settings-view.span">{tab.label}</span>
            </div>
        };
        let attention = (kind == "privacy_safety" && privacy_setup_pending).then(|| tr!("Review needed").into());
        let item = jsx! {
            <SettingsModalSidebarItem icon={tab.icon} iconWeight={tab.icon_weight.unwrap_or(Weight::Fill)} label={label} selected={is_selected}
                attentionLabel={attention} onClick={with!((tab_select) move || tab_select.call(kind))} onRequestContentFocus={focus_content_panel}
                id={tab_id.clone()} controlsId={format!("settings-tabpanel-{kind}")} expandableId={has_sections.then_some(Str::Static(kind))}
                sectionsGroupId={has_sections.then(|| sections_group_id(kind))} />
        };
        let parts = has_sections.then(|| jsx! {
            <SidebarSections tab={kind} tabId={tab_id} sections={sections} isSelectedTab={is_selected}
                expanded={expanded_tab.with(|open| open.as_deref() == Some(kind))} />
        });
        Node::keyed_fragment(Some(kind.into()), vec![item, parts.into_node()])
    };
    let sign_out = move || {
        if leaves() {
            slots::OPEN_LOGOUT.call(());
        }
    };
    let menu = if has_override && use_override {
        jsx! {
            <motion::Div key="custom" initial={faded()} animate={shown()} exit={faded()} transition={transition()} data-flx="app.desktop-settings-view.div--5">
                <div className={styles::backButtonContainer} data-flx="app.desktop-settings-view.back-button-container">
                    <Button variant={ButtonVariant::Secondary} onClick={|| settings_sidebar().set_use_override(false)}
                        leftIcon={jsx! { <ArrowLeftIcon className={cx![DirectionalIcons::mirrored, styles::backIcon]} data-flx="app.desktop-settings-view.back-icon" /> }}
                        data-flx="app.desktop-settings-view.button.set-use-override">
                        {tr!("Back to settings")}
                    </Button>
                </div>
                {settings_sidebar().override_content()}
            </motion::Div>
        }
    } else {
        jsx! {
            <motion::Div key="global" initial={faded()} animate={shown()} exit={faded()} transition={transition()} data-flx="app.desktop-settings-view.div--6">
                {has_override.then(|| jsx! {
                    <div className={styles::backButtonContainer} data-flx="app.desktop-settings-view.back-button-container--2">
                        <Button variant={ButtonVariant::Secondary} onClick={|| settings_sidebar().set_use_override(true)}
                            rightIcon={jsx! { <ArrowRightIcon className={cx![DirectionalIcons::mirrored, styles::backIcon]} data-flx="app.desktop-settings-view.back-icon--2" /> }}
                            data-flx="app.desktop-settings-view.button.set-use-override--2">
                            {tr!("Back to overrides")}
                        </Button>
                    </div>
                })}
                {if nothing_found {
                    jsx! {
                        <div className={styles::noResults} data-flx="app.desktop-settings-view.no-results"><Trans>"No settings found"</Trans></div>
                    }
                } else {
                    let categories: Vec<Node> = filtered_grouped_tabs.into_iter().filter_map(|(category, tabs)| {
                        let tabs: Vec<Node> = tabs.into_iter().filter(|tab| !is_hidden_in_primary_nav(tab.kind)).map(&tab_node).collect();
                        (!tabs.is_empty()).then(|| jsx! {
                            <SettingsModalSidebarCategory key={category.label()} title={jsx! { <Trans>{category.label()}</Trans> }}>
                                {tabs}
                            </SettingsModalSidebarCategory>
                        })
                    }).collect();
                    jsx! {
                        <>
                            {categories}
                            <SettingsModalSidebarItem icon={SignOutIcon::ICON} label={tr!(texts::SIGN_OUT)} danger onClick={sign_out} />
                        </>
                    }
                }}
            </motion::Div>
        }
    };

    let page = SettingsTabPage { tab: selected_tab, initial_subtab: initial_subtab.clone(), initial_guild_id, search_query: None };
    let scroll_key = match is_search_active {
        true => format!("user-settings-search-{}", initial_subtab.as_deref().unwrap_or("root")),
        false => format!("user-settings-{selected_tab}-{}", initial_subtab.as_deref().unwrap_or("root")),
    };
    let title = match &current_tab {
        _ if is_search_active => "Search results",
        Some(tab) => tab.label,
        None => "User settings",
    };
    let close = move || {
        if leaves() {
            modal_commands::pop();
        }
    };
    let section_ids: Rc<[Str]> = match has_sections && !is_search_active {
        true => sections.iter().map(|section| section.id.clone()).collect(),
        false => Rc::from([]),
    };
    let spy = use_scroll_spy(section_ids, scroll_container.get());
    let consumed = move || {
        pending_section.set(None);
        initial_pending_section.set(None);
    };
    let window = jsx! {
        <>
            <SettingsModalDesktopSidebar>
                <SettingsModalSidebarNav header={header} footer={footer}>
                    <AnimatePresence initial={false}>{menu}</AnimatePresence>
                </SettingsModalSidebarNav>
            </SettingsModalDesktopSidebar>
            <SettingsModalDesktopContent ref={content} tabpanelId={format!("settings-tabpanel-{selected_tab}")}
                labelledBy={format!("settings-tab-{selected_tab}")}>
                <SettingsModalHeader title={title} showUnsavedBanner={flash.show_unsaved_banner} flashBanner={flash.flash_banner}
                    tabData={flash.tab_data} onClose={close} />
                <SettingsModalDesktopScroll scrollKey={scroll_key} scroller={scroll_container}>
                    {if is_search_active {
                        jsx! { <AllSettingsRenderer searchQuery={query} searchResults={search_results} initialGuildId={initial_guild_id} /> }
                    } else {
                        current_tab.and_then(|_| get_settings_tab_component(page)).into_node()
                    }}
                </SettingsModalDesktopScroll>
            </SettingsModalDesktopContent>
        </>
    };
    let pending = pending_section.get().or_else(|| initial_pending_section.get());
    provide_scroll_spy(spy, jsx! {
        <>
            {provide_settings_tree(SettingsTreeApi(Some(expanded_tab)), window)}
            <PendingSectionScroller section={pending} onConsumed={consumed} />
        </>
    })
}
