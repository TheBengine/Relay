// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadParentCrumb.tsx

use super::channel_icon;
use css::{DirectionalIcons as directional, ThreadParentCrumb as styles};
use icons::{CaretRightIcon, Weight};
use state::navigation::navigation_commands::select_channel;
use state::{channels, Channel};
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

#[component]
pub fn ThreadParentCrumb(thread: Rc<Channel>, icon_class_name: Str) -> Node {
    let parent = thread.parent_id.and_then(|id| channels().get_channel(id));
    let (Some(parent), Some(guild_id)) = (parent, thread.guild_id) else { return Node::Empty };
    let parent_id = parent.id;
    jsx! {
        <>
            <FocusRing offset={-2.0} data-flx="threads.thread-parent-crumb.focus-ring">
                <button type="button" className={styles::crumb}
                    onClick={move || select_channel(Some(guild_id), Some(parent_id), None, Default::default())}
                    data-flx="threads.thread-parent-crumb.crumb.select-parent">
                    {channel_icon(&parent, &icon_class_name, "threads.thread-parent-crumb.channel-icon")}
                    <span className={styles::crumbName} data-flx="threads.thread-parent-crumb.crumb-name">{parent.name.clone()}</span>
                </button>
            </FocusRing>
            <CaretRightIcon className={cx![directional::mirrored, styles::separator]} weight={Weight::Bold}
                data-flx="threads.thread-parent-crumb.separator" />
        </>
    }
}
