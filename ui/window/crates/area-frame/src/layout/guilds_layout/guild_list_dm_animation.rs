// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/guilds_layout/GuildListDMAnimation.tsx

use super::guild_rail_layout_animation::{
    animate_guild_rail_dm, use_running_animation, GUILD_RAIL_DM_CLOSED_TRANSFORM, GUILD_RAIL_DM_OPEN_TRANSFORM,
};
use super::rows::{dm_list_item, DMItem, ScrollTargetRef};
use crate::awaiting::rail::is_restored_view;
use base::Id;
use css::GuildsLayout as styles;
use state::Channel;
use std::rc::Rc;
use ui::hooks_shared::Shared;
use view::prelude::*;

const DM_LIST_EXIT_DURATION_MS: i32 = 200;
pub const DM_LIST_REMOVAL_DELAY_MS: i32 = DM_LIST_EXIT_DURATION_MS + 120;

#[derive(Clone)]
pub struct DMListRow {
    pub channel: Rc<Channel>,
    pub voice_call_active: bool,
    pub pending_removal: bool,
}

/// Slides in when it comes and out again before it goes.
#[component]
pub fn DMListAnimatedRow(
    channel: Rc<Channel>,
    is_last: bool,
    is_selected: bool,
    pending_removal: bool,
    reduced_motion: bool,
    paused: bool,
    on_hover_start: Callback<Id>,
    on_hover_end: Callback<Id>,
    on_removal_animation_complete: Callback<Id>,
    scroll_target_ref: ScrollTargetRef,
    voice_call_active: bool,
) -> Node {
    let mounted_in_restored_view = use_ref(is_restored_view).get();
    let skip_enter = reduced_motion || mounted_in_restored_view;
    let row_height = if is_last {
        "var(--guild-list-item-box-size)"
    } else {
        "calc(var(--guild-list-item-box-size) + var(--guild-list-item-gap))"
    };
    let item = use_ref(|| None::<HtmlElement>);
    let animation = use_running_animation();
    let previous_transform = use_ref(|| None::<String>);
    let initialized = use_ref(|| false);
    let id = channel.id;
    use_layout_effect(
        (id, on_removal_animation_complete.clone(), pending_removal, reduced_motion, skip_enter),
        move || {
            let node = item.get()?;
            let first = !initialized.replace(true);
            let from = previous_transform.take();
            let removed = move || {
                if pending_removal {
                    on_removal_animation_complete.call(id);
                }
            };
            let still = !pending_removal && (!first || skip_enter) && from.is_none();
            let started = if reduced_motion || still {
                None
            } else {
                animate_guild_rail_dm(&node, pending_removal, from.as_deref())
            };
            let Some(started) = started else {
                removed();
                return None;
            };
            if paused {
                let _ = started.pause();
            }
            animation.start(started, removed);
            Some(move || {
                if !animation.is_running() {
                    return;
                }
                if let Ok(Some(style)) = dom::window().get_computed_style(&node) {
                    previous_transform.set(style.get_property_value("transform").ok());
                }
                animation.cancel();
            })
        },
    );
    use_layout_effect(paused, move || if paused { animation.pause() } else { animation.resume() });
    let margin_bottom = if pending_removal { format!("calc(-1 * {row_height})") } else { "0px".to_owned() };
    let transform = if pending_removal { GUILD_RAIL_DM_CLOSED_TRANSFORM } else { GUILD_RAIL_DM_OPEN_TRANSFORM };
    jsx! {
        <div ref={scroll_target_ref} className={styles::dmListRow}
            style={style! { "height" => row_height, "margin-bottom" => margin_bottom }}
            data-scroll-anchor-key={format!("dm-{id}")} data-pending-removal={pending_removal.then_some("true")}
            data-last-row={is_last.then_some("true")} data-flx="app.guild-list-dm-animation.dm-list-row">
            <div ref={item} className={styles::dmListItemBox} style={style! { "transform" => transform }}
                data-flx="app.guild-list-dm-animation.dm-list-item-box">
                {dm_list_item(DMItem { channel, is_selected, on_hover_start, on_hover_end, voice_call_active })}
            </div>
        </div>
    }
}

/// The rows of the last frame: many changes at once are drawn as one, and none while dragging.
pub fn use_frame_batched_dm_list_rows(rows: &Shared<DMListRow>, paused: bool) -> Shared<DMListRow> {
    let batched = use_state(|| rows.clone());
    let pending = use_ref(|| rows.clone());
    let frame = use_ref(|| None::<Frame>);
    let rows = rows.clone();
    use_effect((rows.clone(), paused), move || {
        if paused {
            frame.set(None);
            return;
        }
        pending.set(rows);
        if frame.with(Option::is_none) {
            frame.set(Some(Frame::next(move |_| {
                frame.set(None);
                batched.set(pending.get());
            })));
        }
    });
    use_effect((), move || move || frame.set(None));
    batched.get()
}
