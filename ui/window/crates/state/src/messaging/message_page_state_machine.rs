// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/MessagePageStateMachine.ts and messaging/utils/MessagePaginationUtils.ts

use base::Id;

#[derive(Clone, Copy, Debug, Default)]
pub struct AroundPaginationStateInput {
    pub limit: u32,
    pub message_count: usize,
    /// `None` is the source's -1: the target is not on the page.
    pub target_index: Option<usize>,
    pub newest_fetched_message_id: Option<Id>,
    pub known_latest_message_id: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AroundPaginationState {
    pub expected_newer: usize,
    pub expected_older: usize,
    pub messages_newer: usize,
    pub messages_older: usize,
    pub has_more_before: bool,
    pub has_more_after: bool,
    pub is_at_known_latest: bool,
}

pub fn calculate_around_pagination_state(input: AroundPaginationStateInput) -> AroundPaginationState {
    let limit = input.limit as usize;
    let expected_newer = limit / 2;
    let expected_older = limit.saturating_sub(1 + expected_newer);
    let messages_newer = input.target_index.unwrap_or(0);
    let messages_older = match input.target_index {
        Some(index) => input.message_count.saturating_sub(index + 1),
        None => input.message_count,
    };
    let is_at_known_latest =
        input.newest_fetched_message_id.is_some() && input.newest_fetched_message_id == input.known_latest_message_id;
    AroundPaginationState {
        expected_newer,
        expected_older,
        messages_newer,
        messages_older,
        has_more_before: expected_older > 0 && messages_older >= expected_older,
        has_more_after: expected_newer > 0 && messages_newer >= expected_newer && !is_at_known_latest,
        is_at_known_latest,
    }
}

/// Both sorted, oldest first. `id` tells an item's id.
pub fn merge_ascending_by_id<T: Clone>(existing: &[T], incoming: Vec<T>, id: impl Fn(&T) -> Id) -> Vec<T> {
    let Some(first) = incoming.first() else { return existing.to_vec() };
    if existing.last().is_none_or(|tail| id(first) > id(tail)) {
        return existing.iter().cloned().chain(incoming).collect();
    }
    let mut merged = Vec::with_capacity(existing.len() + incoming.len());
    let mut left = existing.iter().peekable();
    let mut right = incoming.into_iter().peekable();
    while let (Some(old), Some(new)) = (left.peek(), right.peek()) {
        if id(new) < id(old) {
            merged.extend(right.next());
        } else {
            merged.extend(left.next().cloned());
        }
    }
    merged.extend(left.cloned());
    merged.extend(right);
    merged
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MessagePageStateInput {
    pub before: Option<Id>,
    pub after: Option<Id>,
    pub limit: u32,
    pub message_count: usize,
    pub around_message_id: Option<Id>,
    /// `None` is the source's -1.
    pub around_target_index: Option<usize>,
    pub newest_fetched_message_id: Option<Id>,
    pub known_latest_message_id: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AroundDebug {
    pub messages_newer_than_target: usize,
    pub messages_older_than_target: usize,
    pub expected_newer: usize,
    pub expected_older: usize,
    pub page_filled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessagePageStateModel {
    pub is_before: bool,
    pub is_after: bool,
    pub has_more_before: bool,
    pub has_more_after: bool,
    pub should_warn_missing_around_target: bool,
    pub around_debug: Option<AroundDebug>,
}

pub fn resolve_message_page_state(input: MessagePageStateInput) -> MessagePageStateModel {
    let (is_before, is_after) = (input.before.is_some(), input.after.is_some());
    let page_filled = input.message_count == input.limit as usize;
    let base = MessagePageStateModel {
        is_before,
        is_after,
        has_more_before: page_filled && (is_before || !is_after),
        has_more_after: is_after && page_filled,
        should_warn_missing_around_target: false,
        around_debug: None,
    };
    let Some(around_message_id) = input.around_message_id else { return base };
    let around = calculate_around_pagination_state(AroundPaginationStateInput {
        limit: input.limit,
        message_count: input.message_count,
        target_index: input.around_target_index,
        newest_fetched_message_id: input.newest_fetched_message_id,
        known_latest_message_id: input.known_latest_message_id,
    });
    if input.around_target_index.is_none() {
        let any = input.message_count > 0;
        let past_target = input.newest_fetched_message_id.is_none_or(|newest| newest > around_message_id);
        return MessagePageStateModel {
            has_more_before: any && around.has_more_before,
            has_more_after: any && around.expected_newer > 0 && past_target && !around.is_at_known_latest,
            should_warn_missing_around_target: true,
            ..base
        };
    }
    MessagePageStateModel {
        has_more_before: around.has_more_before,
        has_more_after: around.has_more_after,
        around_debug: Some(AroundDebug {
            messages_newer_than_target: around.messages_newer,
            messages_older_than_target: around.messages_older,
            expected_newer: around.expected_newer,
            expected_older: around.expected_older,
            page_filled,
        }),
        ..base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_around_a_message() {
        let page = MessagePageStateInput {
            limit: 50,
            message_count: 50,
            around_message_id: Some(Id(500)),
            around_target_index: Some(25),
            newest_fetched_message_id: Some(Id(600)),
            known_latest_message_id: Some(Id(900)),
            ..Default::default()
        };
        let state = resolve_message_page_state(page);
        assert_eq!((state.has_more_before, state.has_more_after), (true, true)); // 24 older wanted, 24 there
        let latest = resolve_message_page_state(MessagePageStateInput { known_latest_message_id: Some(Id(600)), ..page });
        assert_eq!((latest.has_more_before, latest.has_more_after), (true, false));
        let missing = MessagePageStateInput { around_target_index: None, newest_fetched_message_id: Some(Id(499)), ..page };
        let missing = resolve_message_page_state(missing);
        assert!(missing.should_warn_missing_around_target && missing.has_more_before && !missing.has_more_after);
        let newest = MessagePageStateInput { limit: 50, message_count: 49, ..Default::default() };
        assert!(!resolve_message_page_state(newest).has_more_before);
    }

    #[test]
    fn merges_two_sorted_lists() {
        assert_eq!(merge_ascending_by_id(&[1u64, 4, 6], vec![2, 5, 9], |n| Id(*n)), [1, 2, 4, 5, 6, 9]);
        assert_eq!(merge_ascending_by_id(&[1u64], vec![2, 3], |n| Id(*n)), [1, 2, 3]);
        assert_eq!(merge_ascending_by_id(&[], vec![2u64], |n| Id(*n)), [2]);
    }
}
