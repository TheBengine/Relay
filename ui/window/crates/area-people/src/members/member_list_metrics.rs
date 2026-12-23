// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MemberListMetrics.ts

use ui_base::theme::rem_from_px;
use view::prelude::*;

pub const MEMBER_LIST_ITEM_HEIGHT_PX: f64 = 44.0;
const MEMBER_LIST_GROUP_DM_ITEM_HEIGHT_PX: f64 = 40.0;
pub const MEMBER_LIST_GROUP_HEADER_HEIGHT_PX: f64 = 32.0;
pub const MEMBER_LIST_SCROLL_CHUNK_PX: f64 = 256.0;
pub const MEMBER_LIST_SUBSCRIPTION_VIEWPORT_RATIO: f64 = 0.5;

pub fn member_list_metrics_style() -> Style {
    style! {
        "--member-list-item-height" => rem_from_px(MEMBER_LIST_ITEM_HEIGHT_PX),
        "--member-list-item-height-group-dm" => rem_from_px(MEMBER_LIST_GROUP_DM_ITEM_HEIGHT_PX),
        "--member-list-group-header-height" => rem_from_px(MEMBER_LIST_GROUP_HEADER_HEIGHT_PX),
    }
}
