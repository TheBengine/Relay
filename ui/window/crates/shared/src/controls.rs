// SPDX-License-Identifier: AGPL-3.0-or-later

use state::guild::guild_count::GuildCounts;
use base::constants::channel_constants::channel_types;
use state::{slots, Channel};
use std::rc::Rc;
use ui_base::motion::{Initial, Target, Transition, Val};
use view::prelude::*;

/// `flxElementClassName` puts it before the classes of every element of our own.
pub const FLX: &str = "flx-element";

/// ui: features/app/components/LongPressable.tsx. Without the press of a finger, which only opens mobile sheets.
#[component]
pub fn LongPressable(on_long_press: Option<Callback>, disabled: bool, children: Node, #[rest] rest: Attrs) -> Node {
    let owns = !disabled && on_long_press.is_some();
    jsx! { <div {..rest} data-long-press-owner={owns.then_some("true")}>{children}</div> }
}

/// ui-base: `createAnimeFlxElement(tag)`; `motion` has no elements of our own names. Shows the end of each movement at once.
#[component]
pub fn AnimeFlx(
    tag: &'static str,
    from: Option<Initial>,
    to: Target,
    leave: Option<Target>,
    tween: Transition,
    #[default(Style::new())] style: Style,
    class_name: Str,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let _ = (from, leave, tween);
    let mut shown = style;
    for name in ["opacity", "border-radius"] {
        shown = match to.get(name) {
            Some(Val::Num(value)) => shown.with(name, *value),
            Some(Val::Text(value)) => shown.with(name, value),
            _ => shown,
        };
    }
    match (to.get("scale"), to.get("translateY")) {
        (Some(Val::Num(scale)), _) => shown = shown.with("transform", format!("scale({scale})")),
        (_, Some(Val::Text(y))) => shown = shown.with("transform", format!("translateY({y})")),
        _ => {}
    }
    let attrs = rest.set("class", cx![FLX, class_name]).set("style", shown);
    Node::element(tag, None, attrs, vec![children])
}

/// area-community: features/guild/components/GuildBadge.tsx; an ordinary community has none.
#[component]
pub fn GuildBadge(features: Rc<[Str]>, badge_ids: Rc<[Str]>, visible_custom_badges: u32, on_light_surface: bool) -> Node {
    let _ = (features, badge_ids, visible_custom_badges, on_light_surface);
    Node::Empty
}

/// ui: features/app/components/skeleton/SkeletonLine.tsx
#[component]
pub fn SkeletonLine(width: Option<&'static str>, height: Option<&'static str>) -> Node {
    use css::Skeleton as styles;
    jsx! {
        <flx-skeleton-line className={cx![FLX, styles::skeleton, styles::radiusPill]}
            style={style! { "--skeleton-width" => width, "--skeleton-height" => height }}
            data-flx="app.skeleton.skeleton-line.flx-skeleton-line" />
    }
}

/// ui: features/ui/action_menu/MenuGroup.tsx
#[component]
pub fn MenuGroup(children: Node, #[rest] rest: Attrs) -> Node {
    jsx! { <div role="group" {..rest}>{children}</div> }
}
/// ui: features/ui/action_menu/MenuItem.tsx
#[component]
pub fn MenuItem(icon: Node, children: Node, #[rest] rest: Attrs) -> Node {
    jsx! { <div role="menuitem" {..rest}>{children}{icon}</div> }
}

/// `<ChannelIcon channel={{type: ChannelTypes.GUILD_VOICE}} />`
pub fn voice_channel_icon(class_name: &'static str, data_flx: &'static str) -> Node {
    if !slots::CHANNEL_ICON.is_filled() {
        return Node::Empty;
    }
    slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: None,
        kind: channel_types::GUILD_VOICE,
        class_name: class_name.into(),
        data_flx: data_flx.into(),
    })
}
/// `GroupDMAvatar`; the slot takes neither `disableStatusIndicator` nor `data-flx`.
pub fn group_dm_avatar(channel: &Rc<Channel>, size: u32) -> Node {
    if !slots::GROUP_DM_AVATAR.is_filled() {
        return Node::Empty;
    }
    slots::GROUP_DM_AVATAR.call(slots::GroupAvatar { channel: channel.clone(), size })
}

/// `withLiveOnlineCount`: the member list may know of more people.
pub fn with_live_online_count(counts: GuildCounts, live: Option<u32>) -> GuildCounts {
    GuildCounts { online_count: counts.online_count.max(live.unwrap_or(0)), ..counts }
}
