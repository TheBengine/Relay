// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/utils/MemberListUtils.ts

use base::{texts, tr, Str};
use state::presence::presence::is_offline_status;
use state::user::locale_utils::get_formatting_locale;
use state::user::nickname_utils::get_display_name;
use state::{presence, User};
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub struct GroupDMMemberGroup {
    pub id: &'static str,
    pub display_name: Str,
    pub users: Vec<Rc<User>>,
}

fn sort_users_by_display_name(users: Vec<Rc<User>>) -> Vec<Rc<User>> {
    let locale = get_formatting_locale();
    let mut named: Vec<_> = users.into_iter().map(|user| (get_display_name(&user), user)).collect();
    named.sort_by(|a, b| base::time::compare(&a.0, &b.0, &locale, "{}"));
    named.into_iter().map(|(_, user)| user).collect()
}

pub fn get_group_dm_member_groups(users: Vec<Rc<User>>) -> Vec<GroupDMMemberGroup> {
    let (offline, online) = users.into_iter().partition(|user| is_offline_status(&presence().get_status(user.id)));
    let groups = [("online", tr!(texts::ONLINE), online), ("offline", tr!(texts::OFFLINE), offline)];
    let groups = groups.into_iter().filter(|(.., users): &(_, _, Vec<Rc<User>>)| !users.is_empty());
    groups.map(|(id, display_name, users)| GroupDMMemberGroup { id, display_name, users: sort_users_by_display_name(users) }).collect()
}
