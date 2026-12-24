// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/RoleMenuItems.tsx, RoleContextMenu.tsx and
// permissions/hooks/useGuildRoleOptions.ts

use css::MenuItems as styles;
use state::permissions::permission_utils::{use_role_hierarchy, Role};
use state::theme::color_utils::int2rgb;
use state::{Guild, GuildRole};
use std::rc::Rc;
use ui::action_menu::CheckboxItem;
use view::prelude::*;

/// `getRoleSwatchColor` of PermissionComponents.tsx
pub fn get_role_swatch_color(role: &GuildRole) -> Str {
    if role.color == 0 { Str::Static("#99aab5") } else { int2rgb(role.color) }
}

/// Every role but "everyone", highest first, and whether this person may give or take it.
pub fn use_guild_role_options(guild: Option<&Rc<Guild>>) -> Vec<(Rc<GuildRole>, bool)> {
    let Some(known) = guild else { return Vec::new() };
    let hierarchy = use_role_hierarchy(guild);
    let mut roles: Vec<Rc<GuildRole>> = known.roles.values().filter(|role| !role.is_everyone()).cloned().collect();
    roles.sort_by(|a, b| b.position.cmp(&a.position).then(a.id.cmp(&b.id)));
    let options = roles.into_iter().map(|role| {
        let can_manage = hierarchy.can_manage_role(Role { id: role.id, position: role.position, permissions: role.permissions });
        (role, can_manage)
    });
    options.collect()
}

#[component]
pub fn RoleMenuItemLabel(role: Rc<GuildRole>, disabled: bool, #[default(Str::Static("ui.action-menu.items.role-menu-items.role-menu-item-label.role-container"))] flx: Str) -> Node {
    jsx! {
        <div role="group" className={styles::roleContainer} data-flx={flx}>
            <div className={styles::roleIcon} style={style! { "background-color" => get_role_swatch_color(&role) }}
                data-flx="ui.action-menu.items.role-menu-items.role-menu-item-label.swatch" />
            <span className={cx![styles::roleName, (disabled, styles::roleDisabled)]}
                data-flx="ui.action-menu.items.role-menu-items.role-menu-item-label.name">{&role.name}</span>
        </div>
    }
}

/// The menu of a role in the source only copies its id, which Relay does not offer.
#[component]
pub fn RoleCheckboxMenuItem(role: Rc<GuildRole>, checked: bool, disabled: bool, on_toggle: Callback) -> Node {
    jsx! {
        <CheckboxItem checked={checked} disabled={disabled} closeOnChange={false} onCheckedChange={move |_: bool| on_toggle.run()}>
            <RoleMenuItemLabel role={role} disabled={disabled}
                flx="ui.action-menu.items.role-menu-items.role-checkbox-menu-item.role-menu-item-label" />
        </CheckboxItem>
    }
}
