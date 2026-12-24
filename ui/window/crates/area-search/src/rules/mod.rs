// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a search is: how it is read, asked, and kept.

pub mod channel_search;
pub mod search_dates;
pub mod search_filter_options;
pub mod search_history;
pub mod search_privacy_utils;
pub mod search_query_parser;
pub mod search_query_tokens;
pub mod search_scope_options;
pub mod search_token_replacement;
pub mod search_utils;

#[cfg(test)]
mod random_texts;
