// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/ChannelPermissionsTab.tsx and
// channel_permissions_tab/{PermissionEditorPanel,SyncWithParentBanner}.tsx

use super::channel_permissions_model::{
    apply_permission_state, use_channel_permissions_model, ChannelPermissionsModel, PermissionsView, MEMBER,
};
use super::channel_permissions_sidebar::ChannelPermissionsSidebar;
use crate::channel::channel_settings_modal::permissions_owner;
use crate::guild::roles::role_editor::matching_permissions;
use crate::said;
use base::wire::Overwrite;
use base::{tr, Id, Permissions};
use css::ChannelPermissionsTab as styles;
use icons::{MagnifyingGlassIcon, TrashIcon, Weight};
use shared::layout_toggle_buttons::LayoutToggleButtons;
use shared::permission_components::{get_permission_state, PermissionOverwriteCategory, PermissionState, PermissionStateButtons};
use state::messaging::polls_rollout::polls_rollout;
use state::permissions::permission_layout::permission_layout;
use state::permissions::permission_utils::{generate_channel_permission_specs, PermissionSpec};
use state::relay::relay_guild_admin::RELAY_CHANNEL_RULE_NOTE;
use state::{guild_members, slots, thread_guilds, Channel};
use std::rc::Rc;
use ui::components::form::Input;
use ui::state::unsaved_changes::TabData;
use ui::state::{settings_sidebar, unsaved_changes};
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const TAB: &str = "permissions";

#[component]
pub fn ChannelPermissionsTab(channel_id: Id) -> Node {
    let model = use_channel_permissions_model(channel_id);
    let query = use_state(Str::default);
    let view = model.view();
    let rules = view.as_ref().map(|view| model.rules(view)).unwrap_or_default();
    let first = rules.first().map(|rule| rule.id);
    use_layout_effect((first, model.selected.get()), move || {
        if model.selected.with(Option::is_none) {
            model.selected.set(first);
        }
    });
    let guild_id = view.as_ref().map(|view| view.guild.id);
    let members: Vec<Id> = rules.iter().filter(|rule| rule.r#type == MEMBER).map(|rule| rule.id).collect();
    use_effect((guild_id, members.clone()), move || {
        if let Some(guild_id) = guild_id.filter(|_| !members.is_empty()) {
            view::spawn(async move { guild_members().hydrate_members(guild_id, &members).await });
        }
    });
    let has_changes = model.has_unsaved_changes();
    use_effect(has_changes, move || unsaved_changes().set_unsaved_changes(TAB, has_changes));
    use_effect((), move || {
        let data = TabData {
            on_reset: Some(Callback::new(move |()| model.reset())),
            on_save: Some(Callback::new(move |()| model.save())),
            ..Default::default()
        };
        unsaved_changes().set_tab_data(TAB, data);
        move || unsaved_changes().clear_unsaved_changes(TAB)
    });
    let is_there = view.is_some();
    use_effect((channel_id, is_there), move || {
        let owner = permissions_owner(channel_id);
        if is_there && !settings_sidebar().has_override() {
            settings_sidebar().set_override(&owner, jsx! { <ChannelPermissionsSidebar model={model} /> }, true);
        }
        move || {
            if settings_sidebar().belongs_to(&owner) {
                settings_sidebar().clear_override(Some(&owner));
            }
        }
    });
    let Some(view) = view.map(Rc::new) else { return Node::Empty };
    let layout = permission_layout();
    let key = format!("{}-{}", if layout.is_comfy() { "comfy" } else { "dense" }, if layout.is_grid() { "grid" } else { "single" });
    let selected = rules.iter().find(|rule| Some(rule.id) == model.selected.get()).copied();
    jsx! {
        <div className={styles::container} data-flx="channel.channel-tabs.channel-permissions-tab.container--2">
            {view.parent().map(|parent| sync_banner(model, &view, &parent))}
            <div className={styles::grid} data-flx="channel.channel-tabs.channel-permissions-tab.grid">
                <div className={styles::right} data-flx="channel.channel-tabs.channel-permissions-tab.right">
                    <div className={styles::rightScroller} key={key} data-flx="channel.channel-tabs.channel-permissions-tab.right-scroller">
                        {selected.map(|rule| editor(model, view.clone(), rule, query))}
                        {slots::RELAY_ACCESS_CHECK.call(channel_id)}
                    </div>
                </div>
            </div>
        </div>
    }
}

fn sync_banner(model: ChannelPermissionsModel, view: &PermissionsView, parent: &Channel) -> Node {
    let is_synced = view.is_synced_with(parent);
    let (class, text, name_flx) = match is_synced {
        true => (
            styles::syncBannerSynced,
            tr!("This channel is synced with the parent category "),
            "channel.channel-tabs.channel-permissions-tab.strong--3",
        ),
        false => (
            styles::syncBannerUnsynced,
            tr!("This channel is not synced with the parent category "),
            "channel.channel-tabs.channel-permissions-tab.strong--4",
        ),
    };
    jsx! {
        <div className={cx![styles::syncBanner, class]} data-flx="channel.channel-tabs.channel-permissions-tab.sync-banner--2">
            <div data-flx="channel.channel-tabs.channel-permissions-tab.div--3">
                {said(text)}
                <strong data-flx={name_flx}>{said(parent.name.clone().unwrap_or_default())}</strong>
                {said(".")}
            </div>
            {(!is_synced).then(|| jsx! {
                <Button small onClick={move || model.sync_with_parent()} disabled={!view.can_manage()}
                    data-flx="channel.channel-tabs.channel-permissions-tab.button.sync-with-parent--2">
                    {said(tr!("Sync with category"))}
                </Button>
            })}
        </div>
    }
}

fn flags_of(specs: &[PermissionSpec]) -> Vec<Permissions> {
    specs.iter().flat_map(|spec| spec.permissions.iter().map(|entry| entry.flag)).collect()
}

/// The state that all of them have, if there is one.
fn common_state(flags: &[Permissions], rule: &Overwrite) -> Option<PermissionState> {
    let mut states = flags.iter().map(|flag| get_permission_state(*flag, rule.allow, rule.deny));
    let first = states.next()?;
    states.all(|state| state == first).then_some(first)
}

fn editor(model: ChannelPermissionsModel, view: Rc<PermissionsView>, rule: Overwrite, query: State<Str>) -> Node {
    let guild_id = view.guild.id;
    let is_everyone = rule.id == guild_id;
    let disabled = !view.can_manage();
    let search = query.get();
    let threads = thread_guilds().is_active(guild_id);
    // Relay has no stage channels.
    let all = generate_channel_permission_specs(view.channel.kind, threads, false, polls_rollout().is_active_in(Some(guild_id)));
    let every_flag = flags_of(&all);
    let specs = matching_permissions(all, &search);
    let nothing_found = specs.is_empty() && !search.is_empty();
    let set_all = with!((view) move |state: PermissionState| {
        let may: Vec<Permissions> = every_flag.iter().copied().filter(|flag| view.may_grant(*flag)).collect();
        model.change(apply_permission_state(rule, &may, state));
    });
    let on_change = Callback::new(move |(flag, state): (Permissions, PermissionState)| {
        model.change(apply_permission_state(rule, &[flag], state));
    });
    let reason = Callback::new(with!((view) move |flag| view.disabled_reason(flag, &rule)));
    let warn = Callback::new(with!((view) move |flag| view.warning(flag, &rule)));
    let state_of_all = common_state(&flags_of(&specs), &rule);
    let categories: Vec<Node> = specs.into_iter().enumerate().map(|(index, spec)| jsx! {
        <PermissionOverwriteCategory key={&spec.title} spec={spec.clone()} allow={rule.allow} deny={rule.deny} onPermissionChange={on_change.clone()}
            disabled={disabled} getPermissionDisabledReason={reason.clone()} getPermissionWarning={warn.clone()} isFirst={index == 0} />
    }).collect();
    let about = if is_everyone { said(tr!("Configure base access for this channel")) } else { RELAY_CHANNEL_RULE_NOTE.into_node() };
    jsx! {
        <>
            <div className={styles::sectionRow} data-flx="channel.channel-tabs.channel-permissions-tab.section-row">
                <div className={styles::sectionHeader} data-flx="channel.channel-tabs.channel-permissions-tab.section-header">
                    <h2 className={styles::sectionTitle} data-flx="channel.channel-tabs.channel-permissions-tab.section-title">
                        {said(tr!("Edit access for {name}", name = view.name_of(&rule)))}
                    </h2>
                    <p className={styles::subtleText} data-flx="channel.channel-tabs.channel-permissions-tab.subtle-text">{about}</p>
                </div>
                {(!is_everyone).then(|| jsx! {
                    <Button variant={ButtonVariant::Secondary} small disabled={disabled} onClick={move || model.remove(rule.id)}
                        leftIcon={jsx! { <TrashIcon size={rem_from_px(18.0)} data-flx="channel.channel-tabs.channel-permissions-tab.trash-icon" /> }}
                        data-flx="channel.channel-tabs.channel-permissions-tab.button.delete-override">
                        {said(tr!("Remove override"))}
                    </Button>
                })}
            </div>
            <div className={styles::sectionRow} data-flx="channel.channel-tabs.channel-permissions-tab.section-row--2">
                <div className={styles::permHeaderRow} data-flx="channel.channel-tabs.channel-permissions-tab.perm-header-row">
                    <p className={styles::permHelp} data-flx="channel.channel-tabs.channel-permissions-tab.perm-help">
                        {said(tr!("Use these buttons to quickly set all permissions."))}
                    </p>
                    <PermissionStateButtons currentState={state_of_all} onStateChange={set_all} disabled={disabled} />
                </div>
            </div>
            <div className={styles::permSearchRow} data-flx="channel.channel-tabs.channel-permissions-tab.perm-search-row">
                <Input type="text" placeholder={tr!("Search permissions…")} value={search}
                    onChange={move |event: AnyEvent| query.set(event.value().into())}
                    leftIcon={jsx! { <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="channel.channel-tabs.channel-permissions-tab.magnifying-glass-icon" /> }}
                    className={styles::permSearchInput}
                    data-flx="channel.channel-tabs.channel-permissions-tab.perm-search-input.set-permission-search-query.text" />
                <LayoutToggleButtons />
            </div>
            <div className={styles::permCategories} data-flx="channel.channel-tabs.channel-permissions-tab.perm-categories">
                {categories}
                {nothing_found.then(|| jsx! {
                    <div className={styles::emptyState} data-flx="channel.channel-tabs.channel-permissions-tab.empty-state">
                        {said(tr!("No permissions found"))}
                    </div>
                })}
            </div>
        </>
    }
}
