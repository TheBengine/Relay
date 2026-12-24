// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/user_profile_modal/MutualFriendItem.tsx, MutualGroupItem.tsx,
// MutualGuildItem.tsx, MutualItemsUtils.ts and MutualItemsDescriptors.ts

use base::wire::ProfileMutualGuild;
use base::{tr, Id};
use css::UserProfileModal as styles;
use state::{channels, guilds, Channel, Guild};
use std::rc::Rc;
use ui::state::context_menu::context_menu;
use view::prelude::*;

pub fn get_mutual_group_channels(user_id: Id) -> Vec<Rc<Channel>> {
    let known = channels().dm_channels();
    known.iter().filter(|channel| channel.is_group_dm() && channel.recipient_ids.contains(&user_id)).cloned().collect()
}

/// The communities both are in, each with the person's nickname there.
pub fn get_mutual_communities(mutual_guilds: &[ProfileMutualGuild]) -> Vec<(Rc<Guild>, Option<Str>)> {
    mutual_guilds.iter().filter_map(|mutual| Some((guilds().get_guild(mutual.id)?, mutual.nick.clone()))).collect()
}

pub fn mutual_items_label(communities: usize, groups: usize) -> Str {
    let count = communities + groups;
    match (communities, groups) {
        (1.., 1..) => tr!("Mutual places ({count})", count = count),
        (_, 1..) => tr!("Mutual groups ({count})", count = count),
        _ => tr!("Mutual communities ({count})", count = count),
    }
}

/// A row with a picture and two lines. `kind`: "friend", "group" or "guild".
#[component]
pub fn MutualItem(
    kind: &'static str,
    picture: Node,
    name: Str,
    line: Node,
    on_click: Callback,
    on_context_menu: Callback<MouseEvent>,
) -> Node {
    let item_ref = use_ref(|| None::<HtmlElement>);
    let is_menu_open = use_computed((), move || {
        let target = context_menu().current().and_then(|menu| menu.target);
        target.is_some_and(|target| item_ref.get().is_some_and(|item| item.contains(Some(&target))))
    });
    let flx = |part: &str| format!("user.user-profile-modal.mutual-{kind}-item.{part}");
    let key_down = with!((on_click) move |event: KeyboardEvent| {
        if ui_base::utils::keyboard_utils::is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            on_click.run();
        }
    });
    let context_menu = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        on_context_menu.call(event);
    };
    let picture = if kind == "friend" {
        picture
    } else {
        jsx! { <div className={styles::mutualItemIconFrame} data-flx={flx("icon-frame")}>{picture}</div> }
    };
    jsx! {
        <div ref={item_ref} className={cx![styles::mutualFriendItem, (is_menu_open, styles::active)]} onClick={on_click} onKeyDown={key_down}
            onContextMenu={context_menu} role="button" tabIndex={0} data-flx={flx("button.click")}>
            {picture}
            <div className={styles::mutualFriendInfo} data-flx={flx("div")}>
                <span className={styles::mutualFriendName} data-flx={flx("span")}>{name}</span>
                {(!line.is_empty()).then(|| jsx! {
                    <span className={styles::mutualFriendUsername} data-flx={flx("span--2")}>{line}</span>
                })}
            </div>
        </div>
    }
}
