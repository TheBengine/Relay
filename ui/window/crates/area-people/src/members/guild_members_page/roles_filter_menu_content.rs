// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/guild_members_page/RolesFilterMenuContent.tsx

use crate::members::awaiting::open_role_context_menu;
use base::{tr, Id};
use css::GuildMembersPage as styles;
use state::theme::color_utils::int2rgb;
use state::GuildRole;
use std::rc::Rc;
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItemPrimitive};
use view::prelude::*;

pub fn role_dot_color(role: &GuildRole) -> Str {
    if role.color == 0 { "var(--text-tertiary)".into() } else { int2rgb(role.color) }
}

/// The menu keeps its own ticks, as what it was opened with does not change.
#[component]
pub fn RolesFilterMenuContent(roles: Vec<Rc<GuildRole>>, role_filter: State<Vec<Id>>) -> Node {
    let local_filter = use_state(|| role_filter.get());
    let clear = move || {
        local_filter.set(Vec::new());
        role_filter.set(Vec::new());
    };
    let toggle = move |role: Id| {
        for filter in [local_filter, role_filter] {
            filter.update(|chosen| match chosen.iter().position(|id| *id == role) {
                Some(place) => {
                    chosen.remove(place);
                }
                None => chosen.push(role),
            });
        }
    };
    let chosen = local_filter.get();
    let items = roles.iter().map(|role| {
        let id = role.id;
        jsx! {
            <CheckboxItem key={id} checked={chosen.contains(&id)} onCheckedChange={move |_: bool| toggle(id)}>
                <div className={styles::roleFilterItem} onContextMenu={|event: MouseEvent| open_role_context_menu(&event)}
                    data-flx="channel.guild-members-page.roles-filter-menu-content.role-filter-item.open-role-context-menu">
                    <span className={styles::roleFilterDot} style={style! { "background-color" => role_dot_color(role) }}
                        data-flx="channel.guild-members-page.roles-filter-menu-content.role-filter-dot" />
                    {&role.name}
                </div>
            </CheckboxItem>
        }
    });
    jsx! {
        <>
            <MenuGroup>
                <MenuItemPrimitive label={tr!("Clear all")} closeOnSelect={false} disabled={chosen.is_empty()} onClick={clear} />
            </MenuGroup>
            <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup>
        </>
    }
}
