// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/guild_roles_tab/RoleEditor.tsx

use super::role_actions;
use super::roles_model::{RolesModel, RolesView};
use crate::said;
use base::{tr, Id, Permissions};
use css::GuildRolesTab as styles;
use icons::{MagnifyingGlassIcon, TrashIcon, Weight};
use shared::layout_toggle_buttons::LayoutToggleButtons;
use shared::match_sorter::match_sorter;
use shared::permission_components::PermissionRoleCategory;
use state::guild::guild_role::GuildRole;
use state::messaging::polls_rollout::polls_rollout;
use state::permissions::permission_utils::{format_permission_label, generate_permission_spec, PermissionSpec};
use state::threads::thread_guilds::thread_guilds;
use std::rc::Rc;
use ui::color_picker::ColorPickerField;
use ui::components::form::Input;
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// Without groups that have nothing left.
pub fn matching_permissions(specs: Vec<PermissionSpec>, query: &str) -> Vec<PermissionSpec> {
    if query.is_empty() {
        return specs;
    }
    let found = specs.into_iter().map(|mut spec| {
        spec.permissions = match_sorter(spec.permissions, query, |entry| vec![entry.title.clone(), entry.description.clone().unwrap_or_default()]);
        spec
    });
    found.filter(|spec| !spec.permissions.is_empty()).collect()
}

/// Why the switch of this permission is off limits.
fn disabled_reason(view: &RolesView, role: &GuildRole, wanted: Permissions) -> Option<Str> {
    if !view.can_manage {
        let label = format_permission_label(Permissions::MANAGE_ROLES, false);
        return Some(tr!("You need the \"{label}\" permission to edit these permissions", label));
    }
    if view.is_owner {
        None
    } else if view.is_locked(role) {
        Some(tr!("You cannot edit a role at or above your highest role"))
    } else if !view.own_permissions().has(wanted) {
        Some(tr!("You cannot grant a permission you don't have"))
    } else {
        warning(view, role.id, wanted)
    }
}

fn warning(view: &RolesView, role: Id, wanted: Permissions) -> Option<Str> {
    view.would_remove_own_permission(wanted, role).then(|| tr!("You cannot remove this permission because it would remove it from you"))
}

#[component]
pub fn RoleEditor(model: RolesModel) -> Node {
    let query = use_state(Str::default);
    let content = model.view().and_then(|view| {
        let original = view.guild.roles.get(&model.selected.get()?).cloned()?;
        Some(editor(model, Rc::new(view), original, query))
    });
    let layout = state::permissions::permission_layout::permission_layout();
    let key = format!("{}-{}", if layout.is_comfy() { "comfy" } else { "dense" }, if layout.is_grid() { "grid" } else { "single" });
    jsx! {
        <div className={styles::container} data-flx="guild.guild-tabs.guild-roles-tab.container--2">
            <div className={styles::right} data-flx="guild.guild-tabs.guild-roles-tab.right">
                <div className={styles::rightScroller} key={key} data-flx="guild.guild-tabs.guild-roles-tab.right-scroller">{content}</div>
            </div>
        </div>
    }
}

fn editor(model: RolesModel, view: Rc<RolesView>, original: Rc<GuildRole>, query: State<Str>) -> Node {
    let role = model.with_updates(&original);
    let id = role.id;
    let is_everyone = role.is_everyone();
    let disabled = view.is_locked(&original) || !view.can_manage;
    let guild = view.guild.id;
    let search = query.get();
    let specs = generate_permission_spec(thread_guilds().is_active(guild), false, polls_rollout().is_active_in(Some(guild)));
    let specs = matching_permissions(specs, &search);
    let nothing_found = specs.is_empty() && !search.is_empty();
    let toggle = with!((role) move |flag: Permissions| {
        let now = if role.permissions.has(flag) { role.permissions - flag } else { role.permissions | flag };
        model.change(id, |update| update.permissions = Some(now));
    });
    let toggle = Callback::new(toggle);
    let reason = Callback::new(with!((view, original) move |flag| disabled_reason(&view, &original, flag)));
    let warn = Callback::new(with!((view) move |flag| warning(&view, id, flag)));
    let categories: Vec<Node> = specs.into_iter().enumerate().map(|(index, spec)| jsx! {
        <PermissionRoleCategory key={&spec.title} spec={spec.clone()} rolePermissions={role.permissions} onPermissionToggle={toggle.clone()} disabled={disabled}
            getPermissionDisabledReason={reason.clone()} getPermissionWarning={warn.clone()} isFirst={index == 0} />
    }).collect();
    jsx! {
        <>
            <div className={styles::sectionRow} data-flx="guild.guild-tabs.guild-roles-tab.section-row">
                <div className={styles::sectionHeader} data-flx="guild.guild-tabs.guild-roles-tab.section-header">
                    <h2 className={styles::sectionTitle} data-flx="guild.guild-tabs.guild-roles-tab.section-title">
                        {said(tr!("Edit \"{name}\"", name = role.name.clone()))}
                    </h2>
                    <p className={styles::subtleText} data-flx="guild.guild-tabs.guild-roles-tab.subtle-text">
                        {said(tr!("Configure role settings and permissions"))}
                    </p>
                </div>
                {(!is_everyone).then(|| jsx! {
                    <Button variant={ButtonVariant::Secondary} small disabled={disabled}
                        leftIcon={jsx! { <TrashIcon size={rem_from_px(18.0)} data-flx="guild.guild-tabs.guild-roles-tab.trash-icon" /> }}
                        onClick={with!((original) move || role_actions::ask_to_delete(model, original.clone()))}
                        data-flx="guild.guild-tabs.guild-roles-tab.button.delete-role">
                        {said(tr!("Delete role"))}
                    </Button>
                })}
            </div>
            <div className={styles::sectionSubtitle} data-flx="guild.guild-tabs.guild-roles-tab.section-subtitle">{said(tr!("Display"))}</div>
            <div className={styles::displayRow} data-flx="guild.guild-tabs.guild-roles-tab.display-row">
                {(!is_everyone).then(|| jsx! {
                    <div className={styles::nameField} data-flx="guild.guild-tabs.guild-roles-tab.name-field">
                        <Input type="text" label={tr!("Role name")} value={&role.name} disabled={disabled} maxLength={100}
                            onChange={move |event: AnyEvent| model.change(id, |update| update.name = Some(event.value().into()))}
                            data-flx="guild.guild-tabs.guild-roles-tab.input.text" />
                    </div>
                })}
                <div className={styles::colorField} data-flx="guild.guild-tabs.guild-roles-tab.color-field">
                    <ColorPickerField label={tr!("Role colour")} description={tr!("Type a colour (hex, rgb(), hsl(), or name) or use the picker.")}
                        value={role.color} onChange={move |color| model.change(id, |update| update.color = Some(color))} disabled={disabled} />
                </div>
            </div>
            <div className={styles::sectionRow} data-flx="guild.guild-tabs.guild-roles-tab.section-row--2">
                <div className={styles::permHeaderRow} data-flx="guild.guild-tabs.guild-roles-tab.perm-header-row">
                    <p className={styles::permHelp} data-flx="guild.guild-tabs.guild-roles-tab.perm-help">
                        {said(tr!("Use this button to quickly clear all permissions."))}
                    </p>
                    <Button variant={ButtonVariant::Secondary} small disabled={disabled}
                        onClick={move || model.change(id, |update| update.permissions = Some(Permissions(0)))}
                        data-flx="guild.guild-tabs.guild-roles-tab.button.clear-permissions">
                        {said(tr!("Clear permissions"))}
                    </Button>
                </div>
            </div>
            <div className={styles::sectionSubtitle} data-flx="guild.guild-tabs.guild-roles-tab.section-subtitle--2">{said(tr!("Permissions"))}</div>
            <div className={styles::permSearchRow} data-flx="guild.guild-tabs.guild-roles-tab.perm-search-row">
                <Input type="text" placeholder={tr!("Search permissions")} value={search} onChange={move |event: AnyEvent| query.set(event.value().into())}
                    leftIcon={jsx! { <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="guild.guild-tabs.guild-roles-tab.magnifying-glass-icon" /> }}
                    className={styles::permSearchInput} data-flx="guild.guild-tabs.guild-roles-tab.perm-search-input.set-permission-search-query.text" />
                <LayoutToggleButtons />
            </div>
            <div className={styles::permCategories} data-flx="guild.guild-tabs.guild-roles-tab.perm-categories">
                {categories}
                {nothing_found.then(|| jsx! {
                    <div className={styles::emptyState} data-flx="guild.guild-tabs.guild-roles-tab.empty-state">{said(tr!("No permissions found"))}</div>
                })}
            </div>
        </>
    }
}
