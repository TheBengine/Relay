// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/popouts/GuildHeaderPopout.tsx

use super::guild_menu_state::{can_access_guild_settings, set_hide_muted_channels};
use super::leave_guild::leave_guild;
use crate::channel::{category_create_modal, channel_create_modal};
use crate::invite::{invite_modal, invite_utils};
use base::{tr, Permissions};
use css::GuildHeaderPopout as styles;
use icons::{BellIcon, FolderPlusIcon, GearIcon, Icon, IconRef, PlusCircleIcon, SignOutIcon, UserPlusIcon};
use state::permissions::permission::On;
use state::relay::relay_guild_admin::relay_leave;
use state::{permission, slots, user_guild_settings, users, Guild};
use std::rc::Rc;
use ui::checkbox::{Checkbox, CheckboxSize};
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::hooks::{use_roving_focus_list, RovingFocus};
use ui_base::state::popouts;
use view::prelude::*;
use view::web::HtmlElement;

fn focus_hovered(event: MouseEvent) {
    if let Ok(item) = event.current_target().dyn_into::<HtmlElement>() {
        let _ = item.focus();
    }
}
fn release_hover_focus(event: MouseEvent) {
    let Ok(item) = event.current_target().dyn_into::<HtmlElement>() else { return };
    let active = item.owner_document().and_then(|document| document.active_element());
    if active.as_ref() != Some(item.as_ref()) {
        return;
    }
    let menu = item.closest(r#"[role="menu"]"#).ok().flatten().and_then(|menu| menu.dyn_into::<HtmlElement>().ok());
    if let Some(menu) = menu {
        let _ = menu.focus();
    }
}

#[component]
pub fn GuildHeaderPopoutItem(title: Str, icon: IconRef, on_click: Option<Callback>, danger: bool) -> Node {
    let select = move || {
        popouts().close_all();
        if let Some(on_click) = &on_click {
            on_click.run();
        }
    };
    jsx! {
        <FocusRing offset={Offset::all(-2.0)}>
            <button type="button" role="menuitem" className={cx![styles::itemButton, (danger, styles::itemDanger)]} onClick={select}
                onMouseEnter={focus_hovered} onMouseLeave={release_hover_focus} data-roving-focus="true"
                data-flx="guild.guild-header-popout.guild-header-popout-item.item-button.select">
                <span className={styles::itemTitle} data-flx="guild.guild-header-popout.guild-header-popout-item.item-title">{title}</span>
                <Icon icon={icon} className={styles::iconMedium} data-flx="guild.guild-header-popout.guild-header-popout-item.icon-medium" />
            </button>
        </FocusRing>
    }
}

#[component]
pub fn GuildHeaderPopoutCheckboxItem(title: Str, checked: bool, on_change: Callback<bool>) -> Node {
    let click = with!((on_change) move || on_change.call(!checked));
    let key_down = with!((click) move |event: KeyboardEvent| {
        if matches!(&*event.key(), "Enter" | " ") {
            event.prevent_default();
            click();
        }
    });
    jsx! {
        <FocusRing offset={Offset::all(-2.0)}>
            <div className={styles::itemButton} onMouseEnter={focus_hovered} onMouseLeave={release_hover_focus} onClick={click}
                onKeyDown={key_down} role="menuitemcheckbox" aria-checked={checked} tabIndex={0} data-roving-focus="true"
                data-flx="guild.guild-header-popout.guild-header-popout-checkbox-item.item-button.click">
                <span className={styles::itemTitle} data-flx="guild.guild-header-popout.guild-header-popout-checkbox-item.item-title">{title}</span>
                <div className={styles::checkboxIcon} data-flx="guild.guild-header-popout.guild-header-popout-checkbox-item.checkbox-icon">
                    <Checkbox checked={checked} onChange={on_change} noFocus size={CheckboxSize(18.75)} aria-hidden={true}
                        data-flx="guild.guild-header-popout.guild-header-popout-checkbox-item.checkbox.change" />
                </div>
            </div>
        </FocusRing>
    }
}

/// The menu under the name of the community.
#[component]
pub fn GuildHeaderPopout(guild: Rc<Guild>) -> Node {
    let id = guild.id;
    let on = On::either(None, Some(id));
    let can_manage_channels = permission().can(Permissions::MANAGE_CHANNELS, on);
    let invitable = invite_utils::get_invitable_channel_id(id);
    let invitable = invitable.filter(|channel| invite_utils::can_invite_to_channel(Some(*channel), Some(id)));
    let hides_muted = user_guild_settings().get_settings_for_scope(Some(id)).hide_muted_channels;
    let list = use_roving_focus_list(RovingFocus::new(r#"[data-roving-focus="true"]"#));
    let open_invite = Callback::new(move |()| {
        if let Some(channel) = invitable {
            invite_modal::open(channel);
        }
    });
    jsx! {
        <div className={styles::container} ref={list} role="menu" aria-orientation="vertical" tabIndex={-1} data-autofocus
            data-flx="guild.guild-header-popout.container">
            {invitable.is_some().then(|| jsx! { <GuildHeaderPopoutItem icon={UserPlusIcon::ICON} title={tr!("Invite members")} onClick={open_invite} /> })}
            {can_access_guild_settings(id).then(|| jsx! {
                <GuildHeaderPopoutItem icon={GearIcon::ICON} title={tr!("Community settings")}
                    onClick={move || slots::OPEN_GUILD_SETTINGS.call((id, None))} />
            })}
            {can_manage_channels.then(|| jsx! {
                <GuildHeaderPopoutItem icon={PlusCircleIcon::ICON} title={tr!("Create channel")}
                    onClick={move || channel_create_modal::open(id, None)} />
            })}
            {can_manage_channels.then(|| jsx! {
                <GuildHeaderPopoutItem icon={FolderPlusIcon::ICON} title={tr!("Create category")}
                    onClick={move || category_create_modal::open(id)} />
            })}
            <GuildHeaderPopoutItem icon={BellIcon::ICON} title={tr!("Notification settings")}
                onClick={move || slots::OPEN_GUILD_NOTIFICATION_SETTINGS.call(id)} />
            <GuildHeaderPopoutCheckboxItem title={tr!("Hide muted channels")} checked={hides_muted}
                onChange={move |checked: bool| set_hide_muted_channels(id, checked)} />
            {(!guild.is_owner(users().current_user_id())).then(|| jsx! {
                <GuildHeaderPopoutItem danger icon={SignOutIcon::ICON} onClick={move || leave_guild(id)} title={relay_leave::MENU} />
            })}
        </div>
    }
}
