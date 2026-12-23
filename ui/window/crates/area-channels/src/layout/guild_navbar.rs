// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/{GuildNavbar,GuildSidebar,GuildDetachedBanner}.tsx

use super::channel_list_content::ChannelListContent;
use super::guild_header::GuildHeader;
use base::constants::guild_constants::guild_features;
use css::{GuildDetachedBanner as banner_styles, GuildNavbar as styles};
use shared::use_animated_image_url::use_animated_image_url;
use shared::use_guild_banner_presentation::{clamp_wide_asset_aspect_ratio, guild_banner_url, use_guild_banner_presentation};
use shared::use_should_animate::ShouldAnimateKind;
use state::user::user_guild_settings_commands::toggle_all_categories_collapsed;
use state::{channels, keybind_manager, Guild};
use ui_base::motion::use_motion_value;
use ui_base::theme::rem_from_px;
use std::rc::Rc;
use view::prelude::*;

/// The frame of a sidebar. `isNative` is never true in Relay, so its corner is never round.
#[component]
pub fn GuildSidebar(header: Node, content: Node) -> Node {
    jsx! {
        <div className={styles::guildNavbarContainer} style={style! { "border-top-left-radius" => "0px" }} data-jump-section="channels"
            data-flx="app.guild-sidebar.guild-navbar">
            {header}
            {content}
        </div>
    }
}

/// Header and channel list of a community.
#[component]
pub fn GuildNavbar(guild: Rc<Guild>) -> Node {
    let scroll_y = use_motion_value(0.0);
    let banner = use_guild_banner_presentation(&guild, &scroll_y);
    let guild_id = guild.id;
    use_effect(guild_id, move || {
        Listener::new(&dom::document(), "keydown", move |event: web::KeyboardEvent| {
            let command = event.ctrl_key() || event.meta_key();
            if !(command && event.shift_key() && !event.alt_key() && event.code() == "KeyA") {
                return;
            }
            event.prevent_default();
            let all = channels().get_guild_channels(guild_id);
            let categories: Vec<_> = all.iter().filter(|channel| channel.is_guild_category()).map(|channel| channel.id).collect();
            if !keybind_manager().is_suspended() && !categories.is_empty() {
                toggle_all_categories_collapsed(Some(guild_id), &categories);
            }
        })
    });
    jsx! {
        <GuildSidebar header={jsx! { <GuildHeader guild={guild.clone()} banner={banner.clone()} /> }}
            content={jsx! { <ChannelListContent key={guild_id} guild={guild.clone()} scrollY={scroll_y} banner={banner} /> }} />
    }
}

const DEFAULT_BANNER_HEIGHT: u32 = 240;

/// A banner that stands in the list instead of behind the name.
#[component]
pub fn GuildDetachedBanner(guild: Rc<Guild>) -> Node {
    let size = guild.banner_width.zip(guild.banner_height).filter(|(width, height)| *width > 0 && *height > 0);
    let aspect_ratio = size.map(|(width, height)| clamp_wide_asset_aspect_ratio(f64::from(width) / f64::from(height)));
    let url = |animated| Some(guild_banner_url(&guild, animated)).filter(|url| !url.is_empty());
    let is_detached = guild.has_feature(guild_features::DETACHED_BANNER);
    let (still, moving) = if is_detached { (url(false), url(true)) } else { (None, None) };
    let banner = use_animated_image_url(still, moving, ShouldAnimateKind::Gif, None, false);
    let Some(url) = banner.image_url.filter(|url| !url.is_empty()) else { return Node::Empty };
    let height = rem_from_px(f64::from(guild.banner_height.unwrap_or(DEFAULT_BANNER_HEIGHT)));
    jsx! {
        <div ref={banner.hover_ref} className={banner_styles::container}
            style={style! {
                "max-height" => "30vh",
                "aspect-ratio" => aspect_ratio.map(|ratio| ratio.to_string()),
                "height" => aspect_ratio.is_none().then_some(height),
            }}
            data-flx="app.guild-detached-banner.container">
            <img src={url} alt="" className={banner_styles::banner} draggable="false" data-flx="app.guild-detached-banner.banner" />
        </div>
    }
}
