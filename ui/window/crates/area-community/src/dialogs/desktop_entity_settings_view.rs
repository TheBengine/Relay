// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/DesktopEntitySettingsView.tsx

//! What the settings of a community and of a channel have in common: the menu, the bar on top, the page.
//! Without the link to "Message history threshold", which Relay does not have.

use base::tr;
use css::{DirectionalIcons, GuildSettingsModal as styles};
use icons::{ArrowLeftIcon, ArrowRightIcon, IconRef, Weight};
use ui::commands::modal_commands;
use ui::dialogs::components::SettingsModalHeader;
use ui::dialogs::shared::settings_modal_layout::*;
use ui::motion::{self, AnimatePresence, Transition};
use ui::state::unsaved_changes::use_unsaved_changes_flash;
use ui::state::{settings_sidebar, unsaved_changes};
use ui::{Button, ButtonVariant};
use ui_base::accessibility::accessibility;
use ui_base::target;
use view::prelude::*;

pub type Tab = &'static str;

#[derive(Clone, PartialEq)]
pub struct EntityTab {
    pub kind: Tab,
    pub label: Node,
    pub icon: IconRef,
    pub icon_weight: Option<Weight>,
    /// The arrow keys only go to it; Enter or Space open it.
    pub requires_explicit_keyboard_activation: bool,
    pub focus_content: bool,
}

#[component]
pub fn DesktopEntitySettingsView(
    /// The title of each part of the menu, and its tabs.
    grouped_settings_tabs: Vec<(Option<&'static str>, Vec<EntityTab>)>,
    selected_tab: Tab,
    on_tab_select: Callback<Tab>,
    override_owner_id: Str,
    override_tab: Tab,
    override_back_label: Str,
    sidebar_title: Node,
    settings_title: Str,
    scroll_key: Str,
    id_prefix: &'static str,
    content: Node,
    /// "Delete …": what it says and does.
    danger_action: Option<(Str, Callback)>,
) -> Node {
    let flash = use_unsaved_changes_flash(Some(selected_tab));
    let still = accessibility().use_reduced_motion();
    let content_ref = use_ref(|| None::<HtmlElement>);
    let focus_content_panel = move || {
        if let Some(content) = content_ref.get() {
            let _ = content.focus();
        }
    };
    let leaves = move || !unsaved_changes().check(selected_tab);
    let tab_select = Callback::new(with!((override_owner_id) move |tab: Tab| {
        if !leaves() {
            return;
        }
        let sidebar = settings_sidebar();
        let owner = &*override_owner_id;
        if tab == override_tab && sidebar.belongs_to(owner) && sidebar.is_dismissed(Some(owner)) {
            sidebar.activate_override(Some(owner));
        }
        on_tab_select.call(tab);
    }));
    let close = move || {
        if leaves() {
            modal_commands::pop();
        }
    };
    let hidden = || target! { "opacity" => if still { 1 } else { 0 } };
    let shown = || target! { "opacity" => 1 };
    let transition = || if still { Transition::none() } else { Transition::tween(0.2).ease(motion::Ease::EaseOut) };
    let sidebar = settings_sidebar();
    let menu = if sidebar.has_override() && sidebar.use_override() {
        jsx! {
            <motion::Div key="custom" initial={hidden()} animate={shown()} exit={hidden()} transition={transition()} data-flx="app.desktop-entity-settings-view.div">
                <div className={styles::sidebarButtonWrapper} data-flx="app.desktop-entity-settings-view.sidebar-button-wrapper">
                    <Button variant={ButtonVariant::Secondary} onClick={|| settings_sidebar().dismiss_override(None)}
                        leftIcon={jsx! { <ArrowLeftIcon className={cx![DirectionalIcons::mirrored, styles::sidebarButtonIcon]} data-flx="app.desktop-entity-settings-view.sidebar-button-icon" /> }}
                        data-flx="app.desktop-entity-settings-view.button.dismiss-override">
                        {tr!("Back to settings")}
                    </Button>
                </div>
                {sidebar.override_content()}
            </motion::Div>
        }
    } else {
        let owner = override_owner_id.clone();
        let can_go_back = sidebar.has_override() && sidebar.belongs_to(&owner) && !sidebar.is_dismissed(Some(&owner));
        let categories: Vec<Node> = grouped_settings_tabs.into_iter().enumerate().map(|(at, (title, tabs))| {
            let tabs: Vec<Node> = tabs.into_iter().map(|tab| {
                let kind = tab.kind;
                let focus = tab.focus_content.then(|| Callback::new(move |()| focus_content_panel()));
                jsx! {
                    <SettingsModalSidebarItem key={kind} icon={tab.icon} label={tab.label} iconWeight={tab.icon_weight.unwrap_or(Weight::Fill)}
                        selected={kind == selected_tab} autoSelectOnKeyboardNavigation={!tab.requires_explicit_keyboard_activation}
                        onClick={with!((tab_select) move || tab_select.call(kind))} onRequestContentFocus={focus}
                        id={format!("{id_prefix}-tab-{kind}")} controlsId={format!("{id_prefix}-tabpanel-{kind}")} />
                }
            }).collect();
            jsx! { <SettingsModalSidebarCategory key={at} title={title.map_or(Node::Empty, |title| title.into_node())}>{tabs}</SettingsModalSidebarCategory> }
        }).collect();
        jsx! {
            <motion::Div key="global" initial={hidden()} animate={shown()} exit={hidden()} transition={transition()} data-flx="app.desktop-entity-settings-view.div--2">
                {can_go_back.then(|| jsx! {
                    <div className={styles::sidebarButtonWrapper} data-flx="app.desktop-entity-settings-view.sidebar-button-wrapper--2">
                        <Button variant={ButtonVariant::Secondary} onClick={move || settings_sidebar().activate_override(Some(&owner))}
                            rightIcon={jsx! { <ArrowRightIcon className={cx![DirectionalIcons::mirrored, styles::sidebarButtonIcon]} data-flx="app.desktop-entity-settings-view.sidebar-button-icon--2" /> }}
                            data-flx="app.desktop-entity-settings-view.button.activate-override">
                            {override_back_label}
                        </Button>
                    </div>
                })}
                {categories}
                {danger_action.map(|(label, act)| jsx! {
                    <SettingsModalSidebarItem icon={icons::TrashIcon::ICON} label={label} danger
                        onClick={move || if leaves() { act.run() }} />
                })}
            </motion::Div>
        }
    };
    jsx! {
        <>
            <SettingsModalDesktopSidebar>
                <div className={styles::sidebarHeader} data-flx="app.desktop-entity-settings-view.sidebar-header">
                    <div className={styles::guildName} data-flx="app.desktop-entity-settings-view.guild-name">{sidebar_title}</div>
                </div>
                <SettingsModalSidebarNav>
                    <AnimatePresence mode={motion::PresenceMode::Wait} initial={false}>{menu}</AnimatePresence>
                </SettingsModalSidebarNav>
            </SettingsModalDesktopSidebar>
            <SettingsModalDesktopContent ref={content_ref} tabpanelId={format!("{id_prefix}-tabpanel-{selected_tab}")}
                labelledBy={format!("{id_prefix}-tab-{selected_tab}")}>
                <SettingsModalHeader title={settings_title} showUnsavedBanner={flash.show_unsaved_banner} flashBanner={flash.flash_banner}
                    tabData={flash.tab_data} onClose={close} />
                <SettingsModalDesktopScroll scrollKey={scroll_key}>{content}</SettingsModalDesktopScroll>
            </SettingsModalDesktopContent>
        </>
    }
}
