// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/useAutocompleteMemberSearch.ts

use crate::utils::autocomplete_option_builders::MEMBER_SEARCH_LIMIT;
use base::Id;
use state::member::guild_member::GuildMember;
use state::member::member_search::{MemberSearchFilters, MemberSearchResult, SearchContext};
use state::{guild_members, member_search};
use std::rc::Rc;
use view::prelude::*;

const MEMBER_FETCH_DEBOUNCE_MS: i32 = 200;

/// The members that fit `query`, while there is one; the server is asked too once the writing pauses.
pub fn use_guild_member_autocomplete_search(guild_id: Option<Id>, query: Option<Str>) -> Rc<Vec<Rc<GuildMember>>> {
    let results = use_state(|| Rc::new(Vec::<Rc<GuildMember>>::new()));
    let search = use_ref(|| None::<SearchContext>);
    let current_guild = use_ref(|| None::<Id>);
    let wait = use_ref(|| None::<Timer>);
    use_effect((), move || {
        let deliver = move |found: Vec<MemberSearchResult>| {
            let guild = current_guild.get();
            let members = guild.map(|guild| found.iter().filter_map(|found| guild_members().get_member(guild, found.id)).collect());
            results.set(Rc::new(members.unwrap_or_default()));
        };
        let context = member_search().get_search_context(move |found| rx::untracked(|| deliver(found)), MEMBER_SEARCH_LIMIT);
        search.set(Some(context.clone()));
        move || {
            context.destroy();
            search.set(None);
            wait.set(None);
        }
    });
    use_effect((query.clone(), guild_id), move || {
        let Some(context) = search.get() else { return };
        wait.set(None);
        let (Some(query), Some(guild)) = (query, guild_id) else {
            current_guild.set(None);
            context.cancel_search();
            if !rx::untracked(|| results.get()).is_empty() {
                results.set(Rc::default());
            }
            return;
        };
        current_guild.set(Some(guild));
        let filters = MemberSearchFilters { guild: Some(guild), ..Default::default() };
        context.begin_search(&query, filters, Default::default(), Default::default(), Default::default());
        wait.set(Some(Timer::after(MEMBER_FETCH_DEBOUNCE_MS, move || {
            view::spawn(async move {
                member_search().fetch_members_in_background(&query, &[guild], None).await;
            });
        })));
    });
    results.get()
}
