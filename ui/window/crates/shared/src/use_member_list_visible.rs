// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/hooks/useMemberListVisible.ts

use base::Id;
use state::member_list;
use view::prelude::*;

const MEMBER_LIST_FIT_QUERY: &str = "(min-width: 1024px)";

fn media_query() -> Option<web::MediaQueryList> {
    dom::window().match_media(MEMBER_LIST_FIT_QUERY).ok()?
}

pub fn use_can_fit_member_list() -> bool {
    let can_fit = use_state(|| media_query().is_some_and(|query| query.matches()));
    use_effect((), move || {
        let query = media_query()?;
        can_fit.set(query.matches());
        Some(Listener::new(&query.clone(), "change", move |_: web::Event| can_fit.set(query.matches())))
    });
    can_fit.get()
}

/// `channel_id` counts only where the channel hides its members at first.
pub fn use_member_list_visible(channel_id: Option<Id>, default_hidden_for_channel: bool) -> bool {
    let can_fit = use_can_fit_member_list();
    can_fit && member_list().is_members_visible(channel_id, default_hidden_for_channel)
}
