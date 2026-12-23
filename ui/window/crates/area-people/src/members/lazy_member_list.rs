// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMembers.tsx (LazyMemberList)

use super::member_list_container::MemberListContainer;
use super::member_list_group_header::MemberListGroupHeader;
use super::member_list_item::MemberListItem;
use super::member_list_metrics::*;
use super::member_list_scroll_memory::*;
use super::member_list_skeleton::{MemberListSkeleton, MemberListSkeletonRow};
use super::member_list_unavailable_fallback::{MemberListUnavailable, MemberListUnavailableFallback};
use super::member_list_viewport_state_machine::resolve_member_list_viewport_model;
use super::row_anchors::{pick_row_anchors, resolve_anchor_shift, RowTops, ANCHOR_MAX_ROW_SHIFT};
use super::use_member_list_subscription::{initial_member_list_subscription_ranges, use_member_list_subscription};
use base::constants::gateway_constants::MEMBER_LIST_RANGE_MAX_SPAN;
use base::constants::guild_constants::guild_operations;
use base::perm::Permissions;
use base::{texts, tr, Id};
use css::ChannelMembers as styles;
use rustc_hash::{FxHashMap, FxHashSet};
use state::member::member_sidebar::layout::*;
use state::member::member_sidebar::range_utils::*;
use state::permissions::permission_utils;
use state::user::nickname_utils;
use state::{member_sidebar, users, Channel, Guild};
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::scroller::use_scroller;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

const MIN_SUBSCRIPTION_BUFFER_ROWS: f64 = 1.0;
const ROW_MOTION_SETTLE_MS: i32 = 220;
const ROW_ENTER_MS: f64 = 200.0;

/// Equal only when it is the very same one.
struct Same<T>(Rc<T>);
impl<T> PartialEq for Same<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The rows as they were drawn last.
#[derive(Default)]
struct RenderedRowLayout {
    identity_key: Str,
    row_tops: RowTops,
    order: Vec<Str>,
    ranges: NormalizedMemberListRanges,
}

#[derive(Clone)]
struct PendingRowLayout {
    layout: Rc<RenderedRowLayout>,
    motion_seq: u32,
    shift: f64,
}

/// Where rows begin, and what is worked out of it.
struct Rows {
    layouts: Vec<MemberListGroupLayout>,
    total: u32,
    /// Where each row begins, and at the end where the last one ends; `None` without headings.
    offsets: Option<Vec<f64>>,
    member_height: f64,
}

impl Rows {
    fn top(&self, index: u32) -> f64 {
        let known = self.offsets.as_ref().and_then(|offsets| offsets.get(index as usize).copied());
        known.unwrap_or(f64::from(index) * self.member_height)
    }
    fn content_height(&self) -> f64 {
        let end = self.offsets.as_ref().and_then(|offsets| offsets.last().copied());
        end.unwrap_or(f64::from(self.total) * self.member_height)
    }
    fn window(&self, scroll_top: f64, client_height: f64, buffer_rows: f64) -> MemberListRangeWindowOptions<'_> {
        MemberListRangeWindowOptions {
            scroll_top,
            client_height,
            row_height: self.member_height,
            buffer_rows,
            total_rows: (self.total > 0).then_some(self.total),
            overscan_pages: Some(0),
            row_offsets: self.offsets.as_deref(),
        }
    }
    fn subscription_ranges(&self, scroll_top: f64, client_height: f64) -> NormalizedMemberListRanges {
        let buffer = (client_height * MEMBER_LIST_SUBSCRIPTION_VIEWPORT_RATIO / self.member_height).ceil();
        let options = self.window(scroll_top, client_height, buffer.max(MIN_SUBSCRIPTION_BUFFER_ROWS));
        let mut ranges = vec![(0, MEMBER_LIST_RANGE_MAX_SPAN)];
        ranges.extend(build_member_list_range_window(&options));
        normalize_member_list_ranges(&ranges)
    }
    fn render_ranges(&self, scroll_top: f64, client_height: f64, chunk: f64) -> NormalizedMemberListRanges {
        let span = quantize_member_list_scroll_span(scroll_top, client_height, chunk);
        build_member_list_render_window(&self.window(span.top, span.height, 0.0))
    }
}

fn initial_member_list_render_ranges() -> NormalizedMemberListRanges {
    let height = dom::window().inner_height().ok().and_then(|height| height.as_f64()).unwrap_or(f64::NAN);
    let row = MEMBER_LIST_ITEM_HEIGHT_PX.min(MEMBER_LIST_GROUP_HEADER_HEIGHT_PX) * app_rem_scale();
    build_initial_member_list_render_window(height, row)
}

fn group_name(guild: &Guild, group_id: &Str) -> Str {
    match &**group_id {
        "online" => tr!(texts::ONLINE),
        "offline" => tr!(texts::OFFLINE),
        _ => Id::parse(group_id).and_then(|id| guild.role(id)).map_or_else(|| group_id.clone(), |role| role.name.clone()),
    }
}

/// Draws only the rows in view, and asks the server for those around them.
#[component]
pub fn LazyMemberList(guild: Rc<Guild>, channel: Rc<Channel>) -> Node {
    let (guild_id, channel_id) = (guild.id, channel.id);
    let render_window_ranges = use_state(initial_member_list_render_ranges);
    let subscription_ranges = use_ref(initial_member_list_subscription_ranges);
    let scroll_frame = use_ref(|| None::<Frame>);
    let pending_scroll_metrics = use_ref(|| None::<(f64, f64)>);
    let scroller = use_scroller();
    let restored_scroll_key = use_ref(|| None::<Str>);
    let viewport_height = use_ref(|| None::<f64>);
    let row_layout = use_ref(|| Rc::new(RenderedRowLayout::default()));
    let row_anchors = use_ref(Vec::<(Str, f64)>::new);
    let anchored_motion_seq = use_ref(|| 0u32);
    let anchor_scroll_top = use_ref(|| None::<f64>);
    let entered_rows = use_ref(FxHashMap::<Str, f64>::default);
    let settled_motion_seq = use_state(|| None::<u32>);
    let pending_row_layout = use_ref(|| None::<PendingRowLayout>);

    let identity_key = member_sidebar().get_list_identity_key(guild_id, channel_id);
    let updates_disabled = guild.disabled_operations & guild_operations::MEMBER_LIST_UPDATES != 0;
    let lacks_permission = users().current_user_id().is_some_and(|user| {
        !permission_utils::can(Permissions::VIEW_CHANNEL_MEMBERS, user, &channel, None, None)
    });
    let subscribe = use_member_list_subscription(guild_id, channel_id, !updates_disabled && !lacks_permission);
    let list = member_sidebar().get_list(guild_id, channel_id);
    let list_groups = list.as_ref().map(|list| list.groups.clone());
    let member_count = list.as_ref().map_or(0, |list| list.member_count);
    // `app_rem_scale` follows it.
    accessibility().zoom_level();
    let rem_scale = app_rem_scale();
    let rows_deps = (list_groups.clone().map(Same), member_count, rem_scale.to_bits());
    let rows = use_memo(rows_deps, || {
        let layouts = build_member_list_layout(list_groups.as_ref().map_or(&[][..], |groups| groups));
        let total = if layouts.is_empty() { member_count } else { get_total_rows_from_layout(&layouts) };
        let member_height = MEMBER_LIST_ITEM_HEIGHT_PX * rem_scale;
        let header_height = MEMBER_LIST_GROUP_HEADER_HEIGHT_PX * rem_scale;
        let offsets =
            (!layouts.is_empty()).then(|| build_member_list_row_offsets(&layouts, total, member_height, header_height));
        Rc::new(Rows { layouts, total, offsets, member_height })
    });
    let total_rows = rows.total;
    let has_payload = list.as_ref().is_some_and(|list| list.has_received_initial_payload);
    let viewport_model = resolve_member_list_viewport_model(has_payload, &render_window_ranges.get());
    let (is_initial_loading, render_ranges) = (viewport_model.is_initial_loading, viewport_model.render_ranges);
    let motion = list.as_ref().map(|list| list.motion).unwrap_or_default();
    let motion_seq = motion.seq;
    let rows_animating = motion.animate && settled_motion_seq.get() != Some(motion_seq);

    use_effect((guild_id, channel_id), move || member_sidebar().attach_member_list_view(guild_id, channel_id));
    use_effect((rows_animating, motion_seq), move || {
        rows_animating.then(|| Timer::after(ROW_MOTION_SETTLE_MS, move || settled_motion_seq.set(Some(motion_seq))))
    });

    let commit_range_update = use_latest(with!((rows, subscribe) move |(scroll_top, client_height): (f64, f64)| {
        let next_subscription = rows.subscription_ranges(scroll_top, client_height);
        let chunk = MEMBER_LIST_SCROLL_CHUNK_PX * rem_scale;
        render_window_ranges.set(rows.render_ranges(scroll_top, client_height, chunk));
        if subscription_ranges.with(|known| *known != next_subscription) {
            subscription_ranges.set(next_subscription.clone());
            subscribe.call(next_subscription);
        }
    }));
    let schedule_range_update = move |scroll_top: f64, client_height: f64| {
        pending_scroll_metrics.set(Some((scroll_top, client_height)));
        if scroll_frame.with(Option::is_some) {
            return;
        }
        let commit = commit_range_update.clone();
        scroll_frame.set(Some(Frame::next(move |_| {
            ui_base::utils::later(scroll_frame.take());
            if let Some(metrics) = pending_scroll_metrics.take() {
                commit.call(metrics);
            }
        })));
    };
    let schedule_range_update_from_scroller = with!((schedule_range_update) move || {
        if scroller.viewport().is_some() {
            let metrics = scroller.metrics();
            schedule_range_update(metrics.scroll_top, metrics.offset_height);
        }
    });
    let handle_scroll = with!((schedule_range_update, identity_key) move || {
        let Some(viewport) = scroller.viewport() else { return };
        let scroll_top = dom::scroll_top(&viewport);
        let is_own = anchor_scroll_top.take().is_some_and(|anchor| (anchor - scroll_top).abs() < 1.0);
        if !is_own {
            member_sidebar().note_member_list_scroll(guild_id, channel_id);
        }
        row_anchors.set(pick_row_anchors(&row_layout.get().row_tops, scroll_top));
        let height = viewport_height.get().unwrap_or_else(|| f64::from(viewport.client_height()));
        viewport_height.set(Some(height));
        schedule_range_update(scroll_top, height);
        if restored_scroll_key.with(|key| key.as_ref() == Some(&identity_key)) {
            remember_member_list_scroll(&identity_key, scroll_top);
        }
    });
    use_layout_effect((identity_key.clone(), is_initial_loading, total_rows), with!((identity_key, schedule_range_update) move || {
        if restored_scroll_key.with(|key| key.as_ref() == Some(&identity_key)) || is_initial_loading || total_rows == 0 {
            return;
        }
        let Some(viewport) = scroller.viewport() else { return };
        restored_scroll_key.set(Some(identity_key.clone()));
        let saved = recall_member_list_scroll(&identity_key);
        if saved > 0.0 {
            dom::set_scroll_top(&viewport, saved);
            schedule_range_update(dom::scroll_top(&viewport), f64::from(viewport.client_height()));
        }
    }));
    use_effect(identity_key.clone(), with!((identity_key) move || move || forget_member_list_scroll(&identity_key)));
    use_layout_effect(Always, move || {
        let Some(pending) = pending_row_layout.take() else { return };
        let viewport = scroller.viewport();
        anchored_motion_seq.set(pending.motion_seq);
        if let Some(viewport) = viewport.as_ref().filter(|_| pending.shift != 0.0) {
            dom::set_scroll_top(viewport, dom::scroll_top(viewport) + pending.shift);
            anchor_scroll_top.set(Some(dom::scroll_top(viewport)));
        }
        let scroll_top = viewport.map_or(0.0, |viewport| dom::scroll_top(&viewport));
        row_anchors.set(pick_row_anchors(&pending.layout.row_tops, scroll_top));
        row_layout.set(pending.layout);
    });
    let handle_resize = with!((schedule_range_update_from_scroller) move || {
        viewport_height.set(None);
        schedule_range_update_from_scroller();
    });
    use_effect((identity_key.clone(), guild_id), move || {
        subscription_ranges.set(initial_member_list_subscription_ranges());
        viewport_height.set(None);
        render_window_ranges.set(initial_member_list_render_ranges());
    });
    use_effect((Same(rows.clone()), subscribe), schedule_range_update_from_scroller);
    use_effect((identity_key.clone(), guild_id), move || {
        move || {
            scroll_frame.set(None);
            pending_scroll_metrics.set(None);
        }
    });

    if lacks_permission || updates_disabled {
        let variant =
            if lacks_permission { MemberListUnavailable::PermissionDenied } else { MemberListUnavailable::Unavailable };
        return jsx! {
            <MemberListContainer channelId={channel_id} identityKey={identity_key}>
                <MemberListUnavailableFallback variant={variant} />
            </MemberListContainer>
        };
    }
    let Some(list) = list.filter(|_| !is_initial_loading) else {
        return jsx! {
            <MemberListContainer channelId={channel_id} identityKey={identity_key}><MemberListSkeleton /></MemberListContainer>
        };
    };

    let known_layout = row_layout.get();
    let previous_layout = Some(&known_layout).filter(|known| known.identity_key == identity_key);
    let tracks_entering_rows = rows_animating && previous_layout.is_some_and(|known| known.ranges == render_ranges);
    let now = base::time::now();
    let enter_class_for = |key: &Str| {
        if !tracks_entering_rows {
            return None;
        }
        let was_there = previous_layout.is_some_and(|known| known.row_tops.get(key).is_some());
        let entered_at = entered_rows.update(|entered| {
            if !was_there {
                entered.entry(key.clone()).or_insert(now);
            }
            entered.get(key).copied()
        });
        entered_at.filter(|at| now - at < ROW_ENTER_MS).map(|_| styles::virtualRowEnter)
    };
    let mut rendered_rows: Vec<(Str, Node)> = Vec::new();
    let mut row_tops = RowTops::default();
    let mut rendered_member_ids = FxHashSet::default();
    let row_indexes = render_ranges.iter().flat_map(|(start, end)| *start..end.saturating_add(1).min(total_rows));
    for row_index in row_indexes {
        let row_top = rows.top(row_index);
        let row_style = style! { "transform" => format!("translateY({})", px(row_top)) };
        if !rows.layouts.is_empty() {
            let Some(layout) = get_group_layout_for_row(&rows.layouts, row_index) else { continue };
            if row_index == layout.header_row_index {
                let role = match &*layout.id {
                    "online" | "offline" => None,
                    id => Id::parse(id).and_then(|id| guild.role(id)),
                };
                let key: Str = format!("group-{}", layout.id).into();
                row_tops.set(key.clone(), row_top);
                let class_name = cx![styles::virtualRow, styles::virtualGroupRow, enter_class_for(&key)];
                rendered_rows.push((key.clone(), jsx! {
                    <MemberListGroupHeader key={key} groupId={&layout.id} guildRole={role} name={group_name(&guild, &layout.id)}
                        count={layout.count} className={class_name} style={row_style} />
                }));
                continue;
            }
        }
        let Some(member) = member_sidebar().materialize_item_member(guild_id, list.items.get(&row_index)) else {
            let key: Str = format!("member-skeleton-{row_index}").into();
            rendered_rows.push((key.clone(), jsx! {
                <div key={key} className={cx![styles::virtualRow, styles::virtualMemberRow]} style={row_style}
                    data-flx="channel.channel-members.lazy-member-list.virtual-row.skeleton--2">
                    <MemberListSkeletonRow index={row_index} />
                </div>
            }));
            continue;
        };
        let user = member.user.clone();
        if !rendered_member_ids.insert(user.id) {
            continue;
        }
        let display_name = match member.nick.as_deref().filter(|nick| !nick.is_empty()) {
            Some(nick) => nickname_utils::format_nickname_for_streamer_mode(nick),
            None => nickname_utils::get_nickname(&user, Some(guild_id), None),
        };
        let key: Str = format!("member-{}", user.id).into();
        row_tops.set(key.clone(), row_top);
        let class_name = cx![styles::virtualRow, styles::virtualMemberRow, enter_class_for(&key)];
        rendered_rows.push((key.clone(), jsx! {
            <div key={key} className={class_name} style={row_style}
                data-flx="channel.channel-members.lazy-member-list.virtual-row.member--2">
                <MemberListItem channelId={channel_id} guildId={guild_id} isOwner={guild.is_owner(Some(user.id))} user={user}
                    roleColor={member.color_string()} guildMember={member} displayName={display_name} />
            </div>
        }));
    }
    let anchor_shift = if motion.anchor && motion_seq != anchored_motion_seq.get() && previous_layout.is_some() {
        row_anchors.with(|anchors| resolve_anchor_shift(anchors, &row_tops, ANCHOR_MAX_ROW_SHIFT * rows.member_height))
    } else {
        0.0
    };
    if rows_animating {
        // Rows that stay keep their place in the document, so that they can glide.
        let order = previous_layout.map_or(&[][..], |known| &known.order);
        let order: FxHashMap<&Str, usize> = order.iter().enumerate().map(|(place, key)| (key, place)).collect();
        rendered_rows.sort_by_key(|(key, _)| order.get(key).copied().unwrap_or(usize::MAX));
    } else {
        entered_rows.update(|entered| entered.clear());
    }
    let layout = RenderedRowLayout {
        identity_key: identity_key.clone(),
        row_tops,
        order: rendered_rows.iter().map(|(key, _)| key.clone()).collect(),
        ranges: render_ranges,
    };
    pending_row_layout.set(Some(PendingRowLayout { layout: Rc::new(layout), motion_seq, shift: anchor_shift }));
    let content_height = rows.content_height();
    let virtual_rows: Vec<Node> = rendered_rows.into_iter().map(|(_, row)| row).collect();
    jsx! {
        <MemberListContainer channelId={channel_id} identityKey={identity_key} handle={scroller} onScroll={handle_scroll}
            onResize={handle_resize} estimatedContentSize={content_height}>
            <div
                className={cx![styles::virtualListContent, (rows_animating && anchor_shift == 0.0, styles::virtualListAnimating)]}
                style={member_list_metrics_style().with("height", px(content_height))}
                data-flx="channel.channel-members.lazy-member-list.virtual-list-content"
            >
                {virtual_rows}
            </div>
        </MemberListContainer>
    }
}
