// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberListViewportStateMachine.ts

// The source makes a machine for every drawing and reads its first state only, so that is all there is here.

use state::member::member_sidebar::range_utils::{
    normalize_member_list_ranges, MemberListRange, NormalizedMemberListRanges,
};

#[derive(Clone, Debug, PartialEq)]
pub struct MemberListViewportModel {
    pub is_initial_loading: bool,
    /// Nothing while the list loads.
    pub render_ranges: NormalizedMemberListRanges,
}

pub fn resolve_member_list_viewport_model(
    has_received_initial_payload: bool,
    requested_ranges: &[MemberListRange],
) -> MemberListViewportModel {
    MemberListViewportModel {
        is_initial_loading: !has_received_initial_payload,
        render_ranges: if has_received_initial_payload {
            normalize_member_list_ranges(requested_ranges)
        } else {
            Vec::new()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_nothing_before_the_first_answer() {
        let model = resolve_member_list_viewport_model(false, &[(0, 20)]);
        assert_eq!(model, MemberListViewportModel { is_initial_loading: true, render_ranges: vec![] });
    }

    #[test]
    fn joins_ranges_that_touch() {
        let model = resolve_member_list_viewport_model(true, &[(21, 30), (0, 20)]);
        assert_eq!(model, MemberListViewportModel { is_initial_loading: false, render_ranges: vec![(0, 30)] });
    }
}
