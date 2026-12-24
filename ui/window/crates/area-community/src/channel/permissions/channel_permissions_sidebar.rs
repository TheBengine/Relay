// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/channel_permissions_tab/
// {ChannelPermissionsSidebar,OverwriteItem,OverwriteContextMenu}.tsx

use super::add_override_popout::AddOverridePopout;
use super::channel_permissions_model::{ChannelPermissionsModel, MEMBER, ROLE};
use crate::said;
use base::wire::Overwrite;
use base::{tr, Id};
use css::ChannelPermissionsTab as styles;
use icons::{PlusIcon, UsersIcon, Weight};
use shared::permission_components::get_role_swatch_color;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use state::users;
use ui::action_menu::context_menu_icons::DeleteIcon;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::context_menu_commands;
use shared::avatars::Avatar;
use ui::{Button, ButtonVariant};
use ui_base::floating::{
    offset, use_click, use_dismiss, use_floating, use_interactions, use_role, Dismiss, Flip, FloatingFocusManager, FloatingOptions,
    Overflow, Placement, Reference, Shift,
};
use ui_base::state::layer_manager::{layer_manager, LayerType};
use view::prelude::*;

#[component]
fn OverwriteContextMenu(is_role: bool, on_delete: Option<Callback>) -> Node {
    jsx! {
        <>
            <MenuGroup data-flx="channel.channel-tabs.channel-permissions-tab.overwrite-context-menu.menu-group" />
            {on_delete.map(|on_delete| jsx! {
                <MenuGroup data-flx="channel.channel-tabs.channel-permissions-tab.overwrite-context-menu.menu-group--2">
                    <MenuItem danger icon={jsx! { <DeleteIcon /> }} onClick={on_delete}
                        data-flx="channel.channel-tabs.channel-permissions-tab.overwrite-context-menu.menu-item.delete">
                        {if is_role { tr!("Remove role") } else { tr!("Remove user") }}
                    </MenuItem>
                </MenuGroup>
            })}
        </>
    }
}

#[component]
fn OverwriteItem(
    model: ChannelPermissionsModel,
    rule: Overwrite,
    name: Str,
    color: u32,
    is_everyone: bool,
    can_delete: bool,
    guild_id: Id,
) -> Node {
    let element = use_ref(|| None::<web::Element>);
    let menu_open = use_context_menu_hover_state(element, true);
    let id = rule.id;
    let is_selected = model.selected.get() == Some(id);
    let is_role = rule.r#type == ROLE;
    let user = users().get_user(id).filter(|_| rule.r#type == MEMBER);
    let icon = if is_role && !is_everyone {
        jsx! {
            <div className={styles::roleDot} style={style! { "background-color" => get_role_swatch_color(color) }}
                data-flx="channel.channel-tabs.channel-permissions-tab.overwrite-item.role-dot" />
        }
    } else if let Some(user) = user {
        jsx! {
            <Avatar user={user} size={12} className={styles::overwriteIcon} guildId={guild_id}
                data-flx="channel.channel-tabs.channel-permissions-tab.overwrite-item.overwrite-icon" />
        }
    } else {
        jsx! { <UsersIcon className={styles::overwriteIcon} data-flx="channel.channel-tabs.channel-permissions-tab.overwrite-item.overwrite-icon--2" /> }
    };
    let on_context_menu = move |event: MouseEvent| {
        let render = move |_: Callback| {
            let on_delete = can_delete.then(|| Callback::new(move |()| model.remove(id)));
            jsx! { <OverwriteContextMenu isRole={is_role} onDelete={on_delete} /> }
        };
        context_menu_commands::open_from_event(&event, render, Default::default());
    };
    let classes = cx![
        styles::overwriteItem,
        (is_selected, styles::overwriteItemSelected),
        (menu_open && !is_selected, styles::overwriteItemContextMenuOpen)
    ];
    jsx! {
        <button ref={element} type="button" aria-pressed={is_selected} className={classes} onClick={move || model.selected.set(Some(id))}
            onContextMenu={on_context_menu} data-flx="channel.channel-tabs.channel-permissions-tab.overwrite-item.overwrite-item.click.button">
            {icon}
            <span className={styles::overwriteName} data-flx="channel.channel-tabs.channel-permissions-tab.overwrite-item.overwrite-name">{name}</span>
        </button>
    }
}

#[component]
pub fn ChannelPermissionsSidebar(model: ChannelPermissionsModel) -> Node {
    let is_open = use_state(|| false);
    let floating = use_floating(FloatingOptions {
        open: Some(is_open.get()),
        on_open_change: Some(Callback::new(move |change: ui_base::floating::OpenChange| is_open.set(change.open))),
        placement: Placement::BOTTOM_START,
        middleware: vec![
            offset(8.0),
            Flip::default().into(),
            Shift { overflow: Overflow::padding(8.0), ..Shift::default() }.into(),
        ],
        ..FloatingOptions::default()
    });
    let click = use_click(&floating);
    let dismiss = use_dismiss(&floating, Dismiss { escape_key: false, ..Dismiss::default() });
    let role = use_role(&floating, "dialog");
    let interactions = use_interactions([click, dismiss, role]);
    let channel_id = model.channel_id;
    let opened = is_open.get();
    use_effect((opened, channel_id), move || {
        let key = Str::from(format!("channel-permissions-add-override-{channel_id}"));
        if opened {
            layer_manager().add_layer(LayerType::Popout, key.clone(), Some(Callback::new(move |()| is_open.set(false))), None);
        }
        move || layer_manager().remove_layer(LayerType::Popout, &key)
    });
    let Some(view) = model.view() else { return Node::Empty };
    let guild_id = view.guild.id;
    let rules = model.rules(&view);
    let popout = opened.then(|| {
        let width = match &floating.elements.reference {
            Some(Reference::Element(element)) => format!("{}px", element.unchecked_ref::<HtmlElement>().offset_width()),
            _ => "auto".into(),
        };
        let own = Attrs::new()
            .set("style", floating.styles().merge(style! { "z-index" => "99999", "width" => width }))
            .set("data-flx", "channel.channel-tabs.channel-permissions-tab.sidebar-content.div--3")
            .refer(floating.set_floating.clone());
        let existing: Vec<Id> = rules.iter().map(|rule| rule.id).collect();
        jsx! {
            <FloatingFocusManager context={floating.clone()}>
                <div {..interactions.floating(own)}>
                    <AddOverridePopout guildId={guild_id} existingOverwriteIds={existing}
                        onSelect={move |(id, kind): (Id, u32)| model.add(id, kind)} onClose={move || is_open.set(false)} />
                </div>
            </FloatingFocusManager>
        }
    });
    let items: Vec<Node> = rules.iter().map(|rule| {
        let is_everyone = rule.id == guild_id;
        let color = view.guild.roles.get(&rule.id).map_or(0, |role| role.color);
        jsx! {
            <OverwriteItem key={rule.id.0} model={model} rule={*rule} name={view.name_of(rule)} color={color} isEveryone={is_everyone}
                canDelete={view.can_manage() && !is_everyone} guildId={guild_id} />
        }
    }).collect();
    let button_place = Attrs::new()
        .set("style", style! { "padding" => "0 8px 8px 8px" })
        .set("data-flx", "channel.channel-tabs.channel-permissions-tab.sidebar-content.div--2")
        .refer(floating.set_reference.clone());
    jsx! {
        <div data-flx="channel.channel-tabs.channel-permissions-tab.sidebar-content.div">
            <div className={styles::leftTitle} style={style! { "padding" => "6px 8px" }}
                data-flx="channel.channel-tabs.channel-permissions-tab.sidebar-content.left-title">
                {said(tr!("Access overrides"))}
            </div>
            <div {..interactions.reference(button_place)}>
                <Button variant={ButtonVariant::Secondary} small disabled={!view.can_manage()}
                    leftIcon={jsx! { <PlusIcon size={18} weight={Weight::Bold} data-flx="channel.channel-tabs.channel-permissions-tab.sidebar-content.plus-icon" /> }}
                    data-flx="channel.channel-tabs.channel-permissions-tab.sidebar-content.button.set-is-add-override-open">
                    {said(tr!("Add override"))}
                </Button>
            </div>
            {popout}
            <div style={style! { "padding" => "0 8px 8px 8px" }} data-flx="channel.channel-tabs.channel-permissions-tab.sidebar-content.div--4">
                {items}
            </div>
        </div>
    }
}
