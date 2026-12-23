// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FavoritesLayout.tsx, without phones

use super::favorites_guild_header::FavoritesGuildHeader;
use super::favorites_list::FavoritesChannelListContent;
use super::favorites_welcome_section::FavoritesWelcomeSection;
use crate::layout::guild_navbar::GuildSidebar;
use base::Id;
use css::GuildLayout as styles;
use state::messaging::favorites::favorites;
use state::navigation::navigation::NavigationMode;
use state::{channels, guilds, navigation, selected_channel};
use view::prelude::*;

#[component]
pub fn FavoritesLayout(children: Node) -> Node {
    let params = router::use_params();
    let channel_id = params.get("channelId").and_then(|id| id.parse::<Id>().ok());
    let shows_welcome = channel_id.is_none() && favorites().get_first_accessible_channel().is_none();
    let favorite = channel_id.and_then(|id| favorites().get_channel(id));
    let is_deleted = favorite.as_ref().is_some_and(|favorite| {
        guilds().get_guild(favorite.guild_id).is_some() && channels().get_channel(favorite.channel_id).is_none()
    });
    use_effect((channel_id, favorite.clone(), is_deleted), move || {
        if channel_id.is_some() && (favorite.is_none() || is_deleted) {
            let valid = rx::untracked(|| selected_channel().get_validated_favorites_channel());
            navigation().navigate_to_favorites(valid, None, NavigationMode::Push);
        }
    });
    let sidebar = jsx! {
        <GuildSidebar header={jsx! { <FavoritesGuildHeader /> }} content={jsx! { <FavoritesChannelListContent /> }} />
    };
    if shows_welcome {
        return jsx! {
            <div className={styles::guildLayoutContainer} data-flx="app.favorites-layout.guild-layout-container">
                <div className={styles::guildLayoutContent} data-flx="app.favorites-layout.guild-layout-content">
                    {sidebar}
                    <div className={styles::guildMainContentWithTopDragRegion} data-flx="app.favorites-layout.guild-main-content">
                        <div className={cx![styles::guildMainTopDragRegion, css::NativeDragRegion::nativeDragRegion]}
                            data-flx="app.native-drag-region.native-drag-region-inner.native-drag-region" />
                        <FavoritesWelcomeSection />
                    </div>
                </div>
            </div>
        };
    }
    jsx! {
        <div className={styles::guildLayoutContainer} data-flx="app.favorites-layout.guild-layout-container--4">
            <div className={styles::guildLayoutContent} data-flx="app.favorites-layout.guild-layout-content--2">
                {sidebar}
                <div className={styles::guildMainContent} data-flx="app.favorites-layout.guild-main-content--4">{children}</div>
            </div>
        </div>
    }
}
