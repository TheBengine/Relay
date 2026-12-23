// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChannelSettingsModal.tsx and
// app/components/dialogs/components/DesktopChannelSettingsView.tsx

use super::channel_delete_modal::ChannelDeleteModal;
use super::channel_settings_constants::{
    get_available_tabs, get_channel_settings_tab_component, ChannelSettingsTab, CATEGORY_SETTINGS, CHANNEL_SETTINGS,
};
use crate::dialogs::desktop_entity_settings_view::{DesktopEntitySettingsView, EntityTab, Tab};
use base::{tr, Id, Permissions};
use css::{GuildSettingsModal as styles, SettingsModalLayout as layout_styles};
use state::{channels, permission, slots};
use ui::commands::modal_commands;
use ui::state::modal::ModalType;
use ui::dialogs::shared::settings_modal_layout::SettingsModalContainer;
use ui::dialogs::{modal, ModalSize};
use ui::state::{settings_sidebar, unsaved_changes};
use view::prelude::*;

/// Whose list of rules stands in the menu, for [`settings_sidebar`].
pub fn permissions_owner(channel: Id) -> Str {
    format!("channel-permissions-{channel}").into()
}

fn entity_tab(tab: &ChannelSettingsTab) -> EntityTab {
    EntityTab {
        kind: tab.kind,
        label: tab.label.into_node(),
        icon: tab.icon,
        icon_weight: None,
        requires_explicit_keyboard_activation: tab.kind == "permissions",
        focus_content: true,
    }
}

#[component]
pub fn ChannelSettingsModal(channel_id: Id, initial_tab: Option<Tab>) -> Node {
    let channel = channels().get_channel(channel_id);
    let selected_tab = use_state(|| initial_tab.unwrap_or("overview"));
    let guild_id = channel.as_ref().and_then(|channel| channel.guild_id);
    let is_there = channel.is_some();
    use_effect(guild_id, move || {
        if let Some(guild) = guild_id {
            host::gateway::connection().sync_guild(guild, false);
        }
    });
    use_effect(is_there, move || {
        if !is_there {
            modal_commands::pop();
        }
    });
    use_effect((), move || move || settings_sidebar().clear_override(Some(&permissions_owner(channel_id))));
    // Which tabs there are is decided when the window opens.
    let tabs = use_memo(channel_id, || {
        rx::untracked(|| channels().get_channel(channel_id)).map(|channel| rx::untracked(|| get_available_tabs(&channel))).unwrap_or_default()
    });
    let Some(channel) = channel else { return Node::Empty };
    let is_category = channel.is_guild_category();
    let settings = if is_category { CATEGORY_SETTINGS } else { CHANNEL_SETTINGS };
    let selected = selected_tab.get();
    let current = tabs.iter().find(|tab| tab.kind == selected);
    let may_delete = !settings_sidebar().use_override() && permission().can(Permissions::MANAGE_CHANNELS, &channel);
    let delete = Callback::new(move |()| modal_commands::push(move || jsx! { <ChannelDeleteModal channelId={channel_id} /> }));
    let title = jsx! {
        <span className={styles::channelNameWithIcon} data-flx="app.desktop-channel-settings-view.channel-name-with-icon">
            {slots::CHANNEL_ICON.call(slots::ChannelIcon {
                channel: Some(channel_id),
                kind: channel.kind,
                class_name: styles::channelNameIcon.into(),
                data_flx: "app.desktop-channel-settings-view.channel-name-icon".into(),
                size: None,
            })}
            <span className={styles::channelNameText} data-flx="app.desktop-channel-settings-view.channel-name">{channel.name.clone()}</span>
        </span>
    };
    let close = move || {
        if !unsaved_changes().check(selected_tab.get()) {
            modal_commands::pop();
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Fullscreen} className={layout_styles::modalRoot} onClose={close} data-flx="channel.channel-settings-modal.modal-root">
            <modal::ScreenReaderLabel text={settings} />
            <SettingsModalContainer fullscreen>
                <DesktopEntitySettingsView
                    groupedSettingsTabs={vec![(None, tabs.iter().map(entity_tab).collect())]}
                    selectedTab={selected}
                    onTabSelect={move |tab: Tab| selected_tab.set(tab)}
                    overrideOwnerId={permissions_owner(channel_id)}
                    overrideTab="permissions"
                    overrideBackLabel={tr!("Back to overrides")}
                    sidebarTitle={title}
                    settingsTitle={current.map_or(settings, |tab| tab.label)}
                    scrollKey={format!("channel-settings-{channel_id}-{selected}")}
                    idPrefix="channel-settings"
                    content={current.map(|tab| get_channel_settings_tab_component(tab.kind, channel_id)).into_node()}
                    dangerAction={may_delete.then(|| (if is_category { tr!("Delete category") } else { tr!("Delete channel") }, delete))}
                />
            </SettingsModalContainer>
        </modal::Root>
    }
}

pub fn open(channel_id: Id, tab: Option<Tab>) {
    let window = modal_commands::modal(move || jsx! { <ChannelSettingsModal channelId={channel_id} initialTab={tab} /> });
    modal_commands::push(window.of_type(ModalType::ChannelSettings));
}
