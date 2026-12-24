// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/shared/FriendSelector.tsx

// Without its own search field (`showSearchInput`): both windows that use it have the field in their header.

use base::constants::user_constants::relationship_types;
use base::{tr, Id};
use css::FriendSelector as styles;
use shared::avatars::StatusAwareAvatar;
use state::user::locale_utils::get_current_locale;
use state::user::nickname_utils;
use state::{relationships, users, User};
use std::rc::Rc;
use ui::checkbox::Checkbox;
use ui::{FocusRing, Scroller};
use view::prelude::*;

/// Names that contain what is searched, under their first letter. `friends` are in order already.
fn grouped<T>(friends: Vec<(Str, T)>, query: &str, compare: impl Fn(&str, &str) -> std::cmp::Ordering) -> Vec<(String, Vec<T>)> {
    let query = query.to_lowercase();
    let mut groups: Vec<(String, Vec<T>)> = Vec::new();
    for (name, friend) in friends {
        if !name.to_lowercase().contains(&query) {
            continue;
        }
        let letter: String = name.chars().next().map(|first| first.to_uppercase().collect()).unwrap_or_default();
        match groups.iter_mut().find(|(known, _)| *known == letter) {
            Some((_, group)) => group.push(friend),
            None => groups.push((letter, vec![friend])),
        }
    }
    groups.sort_by(|(a, _), (b, _)| compare(a, b));
    groups
}

/// The parts of a row are named apart in the source, by the list it stands in.
struct Names {
    ring: &'static str,
    button: &'static str,
    info: &'static str,
    name: &'static str,
    checkbox: &'static str,
}
const STICKY: Names = Names {
    ring: "app.friend-selector.focus-ring",
    button: "app.friend-selector.friend-button",
    info: "app.friend-selector.friend-info",
    name: "app.friend-selector.friend-name",
    checkbox: "app.friend-selector.checkbox-container",
};
const GROUPED: Names = Names {
    ring: "app.friend-selector.focus-ring--2",
    button: "app.friend-selector.friend-button--2",
    info: "app.friend-selector.friend-info--2",
    name: "app.friend-selector.friend-name--2",
    checkbox: "app.friend-selector.checkbox-container--2",
};

#[component]
pub fn FriendSelector(
    selected_user_ids: Vec<Id>,
    on_toggle: Callback<Id>,
    max_selections: Option<usize>,
    #[default(Vec::new())] exclude_user_ids: Vec<Id>,
    search_query: Str,
    on_search_query_change: Callback<Str>,
    /// These stay on top while they are selected.
    #[default(Vec::new())] sticky_user_ids: Vec<Id>,
) -> Node {
    let locale = get_current_locale();
    let compare = |a: &str, b: &str| base::time::compare(a, b, &locale, "{}");
    let mut friends: Vec<(Str, Rc<User>)> = relationships()
        .get_relationships()
        .iter()
        .filter(|known| known.kind == relationship_types::FRIEND && !exclude_user_ids.contains(&known.id))
        .filter_map(|known| users().get_user(known.id))
        .map(|user| (nickname_utils::get_nickname(&user, None, None), user))
        .collect();
    friends.sort_by(|(a, _), (b, _)| compare(a, b));
    let sticky: Vec<Id> = sticky_user_ids.into_iter().filter(|id| selected_user_ids.contains(id)).collect();
    friends.retain(|(_, user)| !sticky.contains(&user.id));
    let groups = grouped(friends, &search_query, compare);
    let is_maxed = max_selections.is_some_and(|most| selected_user_ids.len() >= most);

    let row = |user: &Rc<User>, names: &'static Names| {
        let id = user.id;
        let is_selected = selected_user_ids.contains(&id);
        let can_select = !is_maxed || is_selected;
        let toggle = with!((on_toggle, on_search_query_change) move || {
            if can_select {
                on_search_query_change.call(Str::default());
                on_toggle.call(id);
            }
        });
        let class_name = cx![styles::friendButton, (is_selected, styles::friendButtonSelected), (!can_select, styles::friendButtonDisabled)];
        jsx! {
            <FocusRing key={id} offset={-2.0} enabled={can_select} data-flx={names.ring}>
                <button type="button" onClick={toggle} disabled={!can_select} aria-pressed={is_selected} className={class_name} data-flx={names.button}>
                    <div className={styles::friendInfo} data-flx={names.info}>
                        <StatusAwareAvatar user={user.clone()} size={32} />
                        <span className={styles::friendName} data-flx={names.name}>{nickname_utils::get_nickname(user, None, None)}</span>
                    </div>
                    <div className={styles::checkboxContainer} data-flx={names.checkbox}>
                        <Checkbox checked={is_selected} readOnly={true} aria-hidden={true} />
                    </div>
                </button>
            </FocusRing>
        }
    };
    let list = if groups.is_empty() && sticky.is_empty() {
        let text = if search_query.is_empty() { tr!("You have no friends yet") } else { tr!("No friends found") };
        jsx! {
            <div className={styles::emptyState} data-flx="app.friend-selector.empty-state">
                <p className={styles::emptyStateText} data-flx="app.friend-selector.empty-state-text">{text}</p>
            </div>
        }
    } else {
        let on_top: Vec<Node> = sticky.iter().filter_map(|id| users().get_user(*id)).map(|user| row(&user, &STICKY)).collect();
        let groups: Vec<Node> = groups
            .iter()
            .map(|(letter, friends)| {
                let rows: Vec<Node> = friends.iter().map(|user| row(user, &GROUPED)).collect();
                jsx! {
                    <div key={letter.clone()} data-flx="app.friend-selector.div">
                        <div className={styles::groupLetter} data-flx="app.friend-selector.group-letter">{letter.clone()}</div>
                        <div className={styles::friendsList} data-flx="app.friend-selector.friends-list--2">{rows}</div>
                    </div>
                }
            })
            .collect();
        jsx! {
            <div className={styles::groupsContainer} data-flx="app.friend-selector.groups-container">
                {(!sticky.is_empty()).then(|| jsx! {
                    <div className={styles::friendsList} data-flx="app.friend-selector.friends-list">{on_top}</div>
                })}
                {groups}
            </div>
        }
    };
    jsx! {
        <div className={styles::container} data-flx="app.friend-selector.container">
            <Scroller className={cx![styles::scroller, styles::scrollerNoSearch]} key="friend-selector-scroller" fade={false}
                data-flx="app.friend-selector.scroller">
                {list}
            </Scroller>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stands_under_the_first_letter() {
        let friends = || vec![("mira".into(), 1), ("Åse".into(), 2), ("Bo".into(), 3), ("Mads".into(), 4), ("".into(), 5)];
        let by_text = |a: &str, b: &str| a.cmp(b);
        let all = grouped(friends(), "", by_text);
        assert_eq!(all, [("".into(), vec![5]), ("B".into(), vec![3]), ("M".into(), vec![1, 4]), ("Å".to_owned(), vec![2])]);
        assert_eq!(grouped(friends(), "ÅS", by_text), [("Å".to_owned(), vec![2])]);
    }
}
