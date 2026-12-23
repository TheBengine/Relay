// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/GuildSettingsModal.tsx and
// app/components/dialogs/components/DesktopGuildSettingsView.tsx

use super::guild_delete_modal::GuildDeleteModal;
use super::guild_settings_constants::{
    get_guild_settings_tab_component, get_guild_settings_tabs, Category, GuildSettingsTab, GUILD_SETTINGS,
};
use crate::dialogs::desktop_entity_settings_view::{DesktopEntitySettingsView, EntityTab, Tab};
use base::{tr, Id};
use css::SettingsModalLayout as layout_styles;
use icons::{ArrowSquareOutIcon, Weight};
use state::guild::guild_community_utils::is_stock_community_guild;
use state::guild::guild_settings_modal::NavigationHandler;
use state::navigation::{router_utils, routes};
use state::{emoji_sticker_layout, guild_member_layout, guild_settings_modal, guilds, users, Guild};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::state::modal::ModalType;
use ui::dialogs::shared::settings_modal_layout::SettingsModalContainer;
use ui::dialogs::{modal, ModalSize};
use ui::state::{settings_sidebar, unsaved_changes};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const MODAL_KEY: &str = "guild-settings";

/// "Members" is a page of its own, outside this window.
fn members_label(label: &'static str) -> Node {
    jsx! {
        <span className={layout_styles::externalTabLabel} data-flx="app.desktop-guild-settings-view.external-tab-label">
            <span className={layout_styles::externalTabLabelText} data-flx="app.desktop-guild-settings-view.external-tab-label-text">{label}</span>
            <span className={layout_styles::srOnly} data-flx="app.desktop-guild-settings-view.external-tab-screen-reader-hint">
                {tr!("Opens the Members page. Press Space or Enter to open.")}
            </span>
            <ArrowSquareOutIcon size={rem_from_px(16.0)} weight={Weight::Bold} className={layout_styles::externalTabIcon} aria-hidden="true"
                data-flx="app.desktop-guild-settings-view.external-tab-icon" />
        </span>
    }
}

fn entity_tab(tab: &GuildSettingsTab) -> EntityTab {
    let is_members = tab.kind == "members";
    EntityTab {
        kind: tab.kind,
        label: if is_members { members_label(tab.label) } else { tab.label.into_node() },
        icon: tab.icon,
        icon_weight: None,
        requires_explicit_keyboard_activation: is_members || tab.kind == "roles",
        focus_content: !is_members,
    }
}

#[component]
fn DesktopGuildSettingsView(guild: Rc<Guild>, tabs: Vec<GuildSettingsTab>, selected_tab: Tab, on_tab_select: Callback<Tab>) -> Node {
    let id = guild.id;
    let current = tabs.iter().find(|tab| tab.kind == selected_tab);
    let layout = match selected_tab {
        "emoji" => format!("-emoji-{:?}", emoji_sticker_layout().get_emoji_layout()),
        "stickers" => format!("-stickers-{:?}", emoji_sticker_layout().get_sticker_view_mode()),
        "members" => format!("-members-{:?}", guild_member_layout().get_view_mode()),
        _ => String::new(),
    };
    let groups = Category::ALL.into_iter().filter_map(|category| {
        let tabs: Vec<EntityTab> = tabs.iter().filter(|tab| tab.category == category).map(entity_tab).collect();
        (!tabs.is_empty()).then(|| (category.label(), tabs))
    });
    let can_delete = guild.is_owner(users().current_user_id()) && !is_stock_community_guild(id);
    let delete = Callback::new(move |()| modal_commands::push(move || jsx! { <GuildDeleteModal guildId={id} /> }));
    let title = current.map_or(GUILD_SETTINGS, |tab| tab.label);
    let content = current.map(|tab| get_guild_settings_tab_component(tab.kind, id)).into_node();
    jsx! {
        <DesktopEntitySettingsView
            groupedSettingsTabs={groups.collect::<Vec<_>>()}
            selectedTab={selected_tab}
            onTabSelect={on_tab_select}
            overrideOwnerId={roles_owner(id)}
            overrideTab="roles"
            overrideBackLabel={if selected_tab == "roles" { tr!("Back to roles") } else { tr!("Back to overrides") }}
            sidebarTitle={&guild.name}
            settingsTitle={title}
            scrollKey={format!("guild-settings-{id}-{selected_tab}{layout}")}
            idPrefix="guild-settings"
            content={content}
            dangerAction={can_delete.then(|| (tr!("Delete community"), delete))}
        />
    }
}

/// Whose list of roles stands in the menu, for [`settings_sidebar`].
pub fn roles_owner(guild: Id) -> Str {
    format!("guild-roles-{guild}").into()
}

#[component]
pub fn GuildSettingsModal(guild_id: Id, initial_tab: Option<Tab>) -> Node {
    let guild = guilds().get_guild(guild_id);
    let selected_tab = use_state(|| initial_tab.unwrap_or("overview"));
    let tabs = guild.as_ref().map(|guild| get_guild_settings_tabs(guild)).unwrap_or_default();
    let is_there = guild.is_some();
    use_effect(guild_id, move || host::gateway::connection().sync_guild(guild_id, false));
    use_effect(is_there, move || {
        if !is_there {
            modal_commands::pop_with_key(MODAL_KEY);
        }
    });
    let kinds: Vec<Tab> = tabs.iter().map(|tab| tab.kind).collect();
    use_effect((kinds.clone(), selected_tab.get()), with!((kinds) move || {
        if let Some(first) = kinds.first().filter(|_| !kinds.contains(&selected_tab.get())) {
            selected_tab.set(first);
        }
    }));
    use_effect((guild_id, kinds.clone()), move || {
        let navigate = move |wanted: Str| {
            if let Some(tab) = kinds.iter().find(|kind| **kind == &*wanted) {
                selected_tab.set(tab);
            }
        };
        guild_settings_modal().register(NavigationHandler { guild_id, navigate: Rc::new(navigate) });
        move || guild_settings_modal().unregister(guild_id)
    });
    use_effect((), move || move || settings_sidebar().clear_override(Some(&roles_owner(guild_id))));
    let select = move |tab: Tab| {
        if tab == "members" {
            modal_commands::pop();
            router_utils::transition_to(routes::guild_members(guild_id));
        } else {
            selected_tab.set(tab);
        }
    };
    let close = move || {
        if !unsaved_changes().check(selected_tab.get()) {
            modal_commands::pop();
        }
    };
    let Some(guild) = guild else { return Node::Empty };
    jsx! {
        <modal::Root size={ModalSize::Fullscreen} className={layout_styles::modalRoot} onClose={close} data-flx="guild.guild-settings-modal.modal-root">
            <modal::ScreenReaderLabel text={GUILD_SETTINGS} />
            <SettingsModalContainer fullscreen>
                <DesktopGuildSettingsView guild={guild} tabs={tabs} selectedTab={selected_tab.get()} onTabSelect={select} />
            </SettingsModalContainer>
        </modal::Root>
    }
}

pub fn open(guild_id: Id, tab: Option<Tab>) {
    let window = modal_commands::modal(move || jsx! { <GuildSettingsModal guildId={guild_id} initialTab={tab} /> });
    modal_commands::push_with_key(window.of_type(ModalType::GuildSettings), MODAL_KEY);
}
