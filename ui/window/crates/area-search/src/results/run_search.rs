// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_search_results/ChannelSearchResultsShared.tsx

use crate::rules::channel_search::{SearchState, SortMode};
use crate::rules::search_utils::{search_messages, FoundMessages, MessageSearchParams};
use base::constants::limit_constants::MESSAGE_SEARCH_MAX_PAGE;
use base::{tr, Id, Str};
use icons::{self, IconRef};
use state::{channels, guild_mature_content_agree};
use ui::components::form::extract_error_message;

pub const RESULTS_PER_PAGE: u32 = 25;

/// The pages there are to show, and whether there are more than that.
pub fn get_search_page_count(total: u32, hits_per_page: u32) -> (u32, bool) {
    let pages = total.div_ceil(hits_per_page.max(1)).max(1);
    (pages.min(MESSAGE_SEARCH_MAX_PAGE), pages > MESSAGE_SEARCH_MAX_PAGE)
}

pub fn get_adaptive_visible_page_count() -> u32 {
    let width = view::dom::window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or_default();
    match width {
        ..=420.0 => 3,
        ..=640.0 => 5,
        _ => 7,
    }
}

pub fn get_sort_mode_options() -> [(SortMode, Str); 3] {
    [
        (SortMode::Newest, tr!("Newest")),
        (SortMode::Oldest, tr!("Oldest")),
        (SortMode::Relevant, tr!("Most relevant")),
    ]
}

pub fn sort_icon(mode: SortMode) -> IconRef {
    match mode {
        SortMode::Newest => icons::ClockClockwiseIcon::ICON,
        SortMode::Oldest => icons::ClockCounterClockwiseIcon::ICON,
        SortMode::Relevant => icons::SparkleIcon::ICON,
    }
}

pub fn apply_sort_mode(params: &mut MessageSearchParams, mode: SortMode) {
    let (by, order) = match mode {
        SortMode::Newest => ("timestamp", "desc"),
        SortMode::Oldest => ("timestamp", "asc"),
        SortMode::Relevant => ("relevance", "desc"),
    };
    params.sort_by = Some(by);
    params.sort_order = Some(order);
}

/// Asked in or about a channel for adults that this user already agreed to see: such messages are wanted too.
pub fn apply_mature_content(params: &mut MessageSearchParams, context_channel_id: Id) {
    let agree = guild_mature_content_agree();
    let is_agreed = |id: Id| {
        channels().get_channel(id).is_some_and(|channel| {
            agree.is_gated_content(Some(id), channel.guild_id) && !agree.should_show_gate(Some(id), channel.guild_id)
        })
    };
    let asked = params.channel_id.iter().flatten().copied();
    if std::iter::once(context_channel_id).chain(asked).any(is_agreed) {
        params.include_nsfw = Some(true);
    }
}

/// Never `Idle` or `Loading`.
pub async fn run_channel_search(channel_id: Id, guild_id: Option<Id>, params: MessageSearchParams) -> SearchState {
    if rx::untracked(|| guild_mature_content_agree().should_show_gate(Some(channel_id), guild_id)) {
        let hits_per_page = params.hits_per_page.unwrap_or(RESULTS_PER_PAGE);
        return SearchState::Success(FoundMessages { hits_per_page, page: 1, ..Default::default() });
    }
    match search_messages(channel_id, guild_id, params).await {
        Ok(Some(found)) => SearchState::Success(found),
        Ok(None) => SearchState::Indexing(0),
        Err(error) => SearchState::Error(
            Some(extract_error_message(&error))
                .filter(|reason| !reason.is_empty())
                .unwrap_or_else(|| tr!("An error occurred while searching.")),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_pages() {
        assert_eq!(get_search_page_count(0, 25), (1, false));
        assert_eq!(get_search_page_count(25, 25), (1, false));
        assert_eq!(get_search_page_count(26, 25), (2, false));
        assert_eq!(get_search_page_count(25 * 401, 25), (400, true));
    }
}
