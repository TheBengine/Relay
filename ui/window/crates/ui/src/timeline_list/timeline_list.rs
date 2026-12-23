// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/timeline_list/TimelineList.tsx

use css::TimelineList as styles;
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct TimelineListItem {
    pub key: Str,
    pub content: Node,
}

#[component]
pub fn TimelineList(
    items: Vec<TimelineListItem>,
    ordered: bool,
    clamp_lines: bool,
    class_name: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let class = cx![styles::list, class_name];
    let items = items.into_iter().map(|item| jsx! {
        <li key={item.key} className={styles::item} data-flx="ui.timeline-list.timeline-list.item">
            <span className={cx![styles::text, (clamp_lines, styles::clamped)]} data-flx="ui.timeline-list.timeline-list.text">
                {item.content}
            </span>
        </li>
    });
    let items = items.collect::<Vec<_>>();
    if ordered {
        jsx! { <ol className={class} data-flx="ui.timeline-list.timeline-list.list" {..rest}>{items}</ol> }
    } else {
        jsx! { <ul className={class} data-flx="ui.timeline-list.timeline-list.list" {..rest}>{items}</ul> }
    }
}
