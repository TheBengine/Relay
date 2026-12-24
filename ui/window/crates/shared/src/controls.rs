// SPDX-License-Identifier: AGPL-3.0-or-later

pub use crate::{avatars::StatusAwareAvatar, mention_badge::MentionBadgeAnimated};
use state::guild::guild_count::GuildCounts;
pub use crate::avatars::AvatarStack;
use base::constants::channel_constants::channel_types;
use state::{slots, Channel};
use std::rc::Rc;
use view::prelude::*;

/// `flxElementClassName` puts it before the classes of every element of our own.
pub const FLX: &str = "flx-element";

/// ui: features/app/components/LongPressable.tsx. Without the press of a finger, which only opens mobile sheets.
#[component]
pub fn LongPressable(on_long_press: Option<Callback>, disabled: bool, children: Node, #[rest] rest: Attrs) -> Node {
    let owns = !disabled && on_long_press.is_some();
    jsx! { <div {..rest} data-long-press-owner={owns.then_some("true")}>{children}</div> }
}

/// `MentionBadge size="small"`
#[component]
pub fn SmallMentionBadge(mention_count: u32) -> Node {
    jsx! { <crate::mention_badge::MentionBadge mentionCount={mention_count} size="small" /> }
}

/// area-community: features/guild/components/GuildBadge.tsx; an ordinary community has none.
#[component]
pub fn GuildBadge(features: Rc<[Str]>, #[default(Rc::default())] badge_ids: Rc<[Str]>, #[default(0)] visible_custom_badges: u32, on_light_surface: bool) -> Node {
    let _ = (features, badge_ids, visible_custom_badges, on_light_surface);
    Node::Empty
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
        size: None,
    })
}
/// `GroupDMAvatar`; the slot does not take `data-flx`.
pub fn group_dm_avatar(channel: &Rc<Channel>, size: u32) -> Node {
    group_avatar(channel, size, false)
}
/// `GroupDMAvatar` with `disableStatusIndicator`
pub fn group_dm_avatar_without_status(channel: &Rc<Channel>, size: u32) -> Node {
    group_avatar(channel, size, true)
}
fn group_avatar(channel: &Rc<Channel>, size: u32, hides_status: bool) -> Node {
    if !slots::GROUP_DM_AVATAR.is_filled() {
        return Node::Empty;
    }
    slots::GROUP_DM_AVATAR.call(slots::GroupAvatar { channel: channel.clone(), size, hides_status })
}

/// `withLiveOnlineCount`: the member list may know of more people.
pub fn with_live_online_count(counts: GuildCounts, live: Option<u32>) -> GuildCounts {
    GuildCounts { online_count: counts.online_count.max(live.unwrap_or(0)), ..counts }
}

/// `AvatarStack` with `children` in place of users: any small round pictures, half over each other.
#[component]
pub fn PictureStack(pictures: Vec<Node>, size: f64, max_visible: usize) -> Node {
    use css::AvatarStack as styles;
    use ui_base::theme::rem_from_px;
    let remaining = pictures.len().saturating_sub(max_visible);
    let visible = pictures.len().min(max_visible);
    let pictures = pictures.into_iter().take(max_visible).enumerate().map(|(index, picture)| {
        let masked = index + 1 < visible || remaining > 0;
        jsx! {
            <div key={index} className={cx![styles::avatar, (masked, styles::withMask)]} data-flx="ui.avatars.avatar-stack.avatar--2">{picture}</div>
        }
    });
    let geometry = style! {
        "--avatar-size" => rem_from_px(size),
        "--avatar-overlap" => rem_from_px((size * -0.35).round()),
        "--avatar-outline" => rem_from_px((size * 0.05).round().clamp(1.0, 3.0)),
    };
    jsx! {
        <div className={styles::container} style={geometry} data-flx="ui.avatars.avatar-stack.container">
            {pictures.collect::<Vec<_>>()}
            {(remaining > 0).then(|| jsx! {
                <div className={styles::remainingCount} data-flx="ui.avatars.avatar-stack.remaining-count">{format!("+{remaining}")}</div>
            })}
        </div>
    }
}
