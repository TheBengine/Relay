// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/guild_members_page/SearchApi.ts and GuildMembersPageShared.ts

use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::{Deserialize, Serialize};
use state::app::endpoints;
use state::user::nickname_utils::format_nickname_for_streamer_mode;
use state::user::user_tag_utils::format_user_tag;
use state::{guild_members, users};

pub static LOGGER: Logger = Logger::new("GuildMembersPage");
pub const SEARCH_DEBOUNCE_MS: i32 = 300;
pub const DEFAULT_PAGE_SIZE: u32 = 25;
pub const INDEXING_POLL_INTERVAL_MS: i32 = 5000;
pub const MAX_VISIBLE_PAGES: u32 = 7;
pub const PAGE_SIZE_OPTIONS: &[u32] = &[12, 25, 50, 100];

#[derive(Clone, Deserialize)]
pub struct SearchableGuildMember {
    user_id: Id,
    username: Str,
    discriminator: Str,
    global_name: Option<Str>,
    nickname: Option<Str>,
    role_ids: Vec<Id>,
    is_bot: bool,
}

#[derive(Deserialize)]
pub struct GuildMemberSearchResponse {
    pub members: Vec<SearchableGuildMember>,
    pub total_result_count: u32,
    pub indexing: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct SearchParams {
    limit: u32,
    offset: u32,
    sort_by: &'static str,
    sort_order: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    query: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    role_ids: Vec<Id>,
}

#[derive(Clone, PartialEq)]
pub struct MemberDisplayData {
    pub user_id: Id,
    pub display_name: Str,
    pub tag: Str,
    pub nickname: Option<Str>,
    pub role_ids: Vec<Id>,
}

pub async fn search_guild_members(guild_id: Id, params: &SearchParams) -> Result<GuildMemberSearchResponse, Error> {
    http::post(endpoints::guild_members_search(guild_id)).json(params).send().await
}

pub fn to_member_display_data(found: SearchableGuildMember, guild_id: Id) -> MemberDisplayData {
    let member = guild_members().get_member(guild_id, found.user_id);
    let names = [member.and_then(|member| member.nick.clone()), found.nickname.clone(), found.global_name];
    let resolved = names.into_iter().flatten().find(|name| !name.is_empty()).unwrap_or_else(|| found.username.clone());
    let tag = match users().get_user(found.user_id) {
        Some(user) => user.tag(),
        None => format_user_tag(&found.username, &found.discriminator, found.is_bot, None),
    };
    MemberDisplayData {
        user_id: found.user_id,
        display_name: format_nickname_for_streamer_mode(&resolved),
        tag,
        nickname: found.nickname,
        role_ids: found.role_ids,
    }
}

pub fn build_member_search_params(query: &str, page: u32, page_size: u32, role_filter: &[Id]) -> SearchParams {
    SearchParams {
        limit: page_size,
        offset: page.saturating_sub(1) * page_size,
        sort_by: "joinedAt",
        sort_order: "desc",
        query: (!query.is_empty()).then(|| query.to_owned()),
        role_ids: role_filter.to_vec(),
    }
}

/// People who left since the server counted are not shown, once that is known.
pub fn get_displayed_members(members: &[MemberDisplayData], guild_id: Id, verified: bool) -> Vec<MemberDisplayData> {
    let is_here = |data: &&MemberDisplayData| !verified || guild_members().get_member(guild_id, data.user_id).is_some();
    members.iter().filter(is_here).cloned().collect()
}

pub struct MembersTableStateParams {
    pub is_busy: bool,
    pub search_error: bool,
    pub displayed_member_count: usize,
    pub total_pages: u32,
    pub total_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MembersTableState {
    pub show_progress: bool,
    pub show_empty_search: bool,
    pub show_error: bool,
    pub show_pagination: bool,
    pub show_footer: bool,
}

pub fn get_members_table_state(params: MembersTableStateParams) -> MembersTableState {
    let data_ready = !params.is_busy;
    let show_error = data_ready && params.search_error;
    let show_empty_search = data_ready && params.displayed_member_count == 0 && !params.search_error;
    let has_rows = data_ready && !show_error && !show_empty_search;
    MembersTableState {
        show_progress: !data_ready,
        show_empty_search,
        show_error,
        show_pagination: has_rows && params.total_pages > 1,
        show_footer: has_rows && params.total_count > 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_as_the_source_does() {
        let asked = |params: SearchParams| serde_json::to_string(&params).unwrap_or_default();
        assert_eq!(
            asked(build_member_search_params("", 1, 25, &[])),
            r#"{"limit":25,"offset":0,"sort_by":"joinedAt","sort_order":"desc"}"#
        );
        assert_eq!(
            asked(build_member_search_params("mi", 3, 50, &[Id(7)])),
            r#"{"limit":50,"offset":100,"sort_by":"joinedAt","sort_order":"desc","query":"mi","role_ids":["7"]}"#
        );
    }

    #[test]
    fn shows_one_thing_at_a_time() {
        let state = |is_busy, search_error, displayed_member_count| {
            let shown = get_members_table_state(MembersTableStateParams {
                is_busy,
                search_error,
                displayed_member_count,
                total_pages: 2,
                total_count: 30,
            });
            [shown.show_progress, shown.show_error, shown.show_empty_search, shown.show_pagination, shown.show_footer]
        };
        assert_eq!(state(true, false, 5), [true, false, false, false, false]);
        assert_eq!(state(false, true, 0), [false, true, false, false, false]);
        assert_eq!(state(false, false, 0), [false, false, true, false, false]);
        assert_eq!(state(false, false, 5), [false, false, false, true, true]);
    }
}
