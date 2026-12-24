// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/GroupDMWelcomeSection.tsx

use crate::group::group_dm_avatar::GroupDMAvatar;
use base::tr;
use css::GroupDMWelcomeSection as styles;
use icons::{NotePencilIcon, UserPlusIcon};
use state::channel::channel_utils::get_dm_display_name;
use state::channel::group_dm_utils::is_group_dm_full;
use state::slots::{self, MenuFor};
use state::{runtime_config, Channel};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::commands::context_menu_commands;
use ui::Trans;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn GroupDMWelcomeSection(channel: Rc<Channel>) -> Node {
    let id = channel.id;
    let display_name = get_dm_display_name(&channel);
    let dm_picker_available = runtime_config().dm_picker_available();
    let open_menu = with!((channel) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let channel = channel.clone();
        let menu = move |on_close: Callback| slots::GROUP_DM_CONTEXT_MENU.call(MenuFor { about: channel.clone(), on_close });
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });
    let (strong, ending) = if dm_picker_available {
        ("channel.direct-message.group-dm-welcome-section.strong", tr!(". Add friends to get the group going."))
    } else {
        ("channel.direct-message.group-dm-welcome-section.strong--2", ".".into())
    };
    let pencil = jsx! {
        <NotePencilIcon size={rem_from_px(18.0)} weight="bold" data-flx="channel.direct-message.group-dm-welcome-section.note-pencil-icon" />
    };
    let plus = jsx! {
        <UserPlusIcon size={rem_from_px(18.0)} weight="bold" data-flx="channel.direct-message.group-dm-welcome-section.user-plus-icon" />
    };
    jsx! {
        <div className={styles::welcomeSection} data-flx="channel.direct-message.group-dm-welcome-section.welcome-section">
            <button type="button" className={styles::profileSection} onContextMenu={open_menu} aria-haspopup="menu"
                data-flx="channel.direct-message.group-dm-welcome-section.profile-section.group-context-menu.button">
                <GroupDMAvatar channel={channel.clone()} size={80} />
                <span className={styles::groupName} data-flx="channel.direct-message.group-dm-welcome-section.group-name">{display_name.clone()}</span>
            </button>
            <p className={styles::welcomeText} data-flx="channel.direct-message.group-dm-welcome-section.welcome-text">
                <Trans>{tr!("Welcome to ")}</Trans>
                <strong data-flx={strong}><Trans>{display_name}</Trans></strong>
                <Trans>{ending}</Trans>
            </p>
            <div className={styles::actions} data-flx="channel.direct-message.group-dm-welcome-section.actions">
                <Button variant={ButtonVariant::Secondary} leftIcon={pencil} onClick={move || slots::EDIT_GROUP.call(id)} fitContent
                    data-flx="channel.direct-message.group-dm-welcome-section.button.open-edit-group">
                    <Trans>{tr!("Edit group")}</Trans>
                </Button>
                {(dm_picker_available && !is_group_dm_full(Some(&channel))).then(|| jsx! {
                    <Button variant={ButtonVariant::Primary} leftIcon={plus} onClick={move || slots::ADD_FRIENDS_TO_GROUP.call(id)} fitContent
                        data-flx="channel.direct-message.group-dm-welcome-section.button.add-friends">
                        <Trans>{tr!("Add friends to group")}</Trans>
                    </Button>
                })}
            </div>
        </div>
    }
}
