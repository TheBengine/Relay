// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildFolderItem.tsx: its icons and what is asked of its communities.

use shared::avatars::GuildAcronym;
use super::voice_badge::VoiceBadgeActivity;
use crate::stores::rail_items::{guild_rail_icon_url, voice_states_in_guild, FLX};
use base::constants::user_constants::guild_folder_icons;
use css::GuildFolderItem as styles;
use icons::{BookmarkSimpleIcon, FolderIcon, GameControllerIcon, HeartIcon, MusicNoteIcon, ShieldIcon, StarIcon};
use state::{channels, Guild};
use std::rc::Rc;
use ui::utils::use_image_recovery::use_recovering_background_image_url;
use view::prelude::*;

pub fn derive_guild_folder_name(guilds: &[Rc<Guild>]) -> String {
    guilds.iter().take(3).map(|guild| &*guild.name).collect::<Vec<&str>>().join(", ")
}

pub fn get_folder_color(color: Option<u32>, is_light_theme: bool) -> String {
    match color {
        Some(color) if color != 0 => format!("#{color:06x}"),
        _ if is_light_theme => "var(--brand-primary)".into(),
        _ => "var(--brand-primary-light)".into(),
    }
}

pub fn render_collapsed_folder_icon(icon: &str) -> Node {
    macro_rules! icon {
        ($icon:ident, $flx:literal) => {
            jsx! {
                <$icon weight="fill" className={styles::folderIcon}
                    data-flx={concat!("app.sidebar-nav.guild-folder-item.render-collapsed-folder-icon.folder-icon", $flx)} />
            }
        };
    }
    match icon {
        guild_folder_icons::STAR => icon!(StarIcon, ""),
        guild_folder_icons::HEART => icon!(HeartIcon, "--2"),
        guild_folder_icons::BOOKMARK => icon!(BookmarkSimpleIcon, "--3"),
        guild_folder_icons::GAME_CONTROLLER => icon!(GameControllerIcon, "--4"),
        guild_folder_icons::SHIELD => icon!(ShieldIcon, "--5"),
        guild_folder_icons::MUSIC_NOTE => icon!(MusicNoteIcon, "--6"),
        _ => icon!(FolderIcon, "--7"),
    }
}

/// What anybody does in a call of one of the communities; `None` when nobody is in one.
pub fn resolve_folder_voice_activity(guilds: &[Rc<Guild>]) -> Option<VoiceBadgeActivity> {
    let (mut has_voice, mut has_video) = (false, false);
    for guild in guilds {
        for (channel, states) in voice_states_in_guild(guild.id).iter() {
            if channels().get_channel(*channel).is_some_and(|channel| channel.is_stage()) {
                continue;
            }
            for state in states.iter() {
                if state.self_stream.or(false) {
                    return Some(VoiceBadgeActivity::Screenshare);
                }
                has_voice = true;
                has_video |= state.self_video.or(false);
            }
        }
    }
    has_voice.then_some(if has_video { VoiceBadgeActivity::Video } else { VoiceBadgeActivity::Voice })
}

/// One of the four in a closed folder.
#[component]
pub fn MiniGuildIcon(guild: Rc<Guild>) -> Node {
    match use_recovering_background_image_url(guild_rail_icon_url(&guild, false)) {
        Some(icon_url) => jsx! {
            <flx-app-mini-guild-icon
                className={cx![FLX, styles::miniGuildIcon]}
                style={style! { "background-image" => format!("url({icon_url})") }}
                data-flx="app.sidebar-nav.guild-folder-item.mini-guild-icon.mini-guild-icon"
            />
        },
        None => jsx! {
            <flx-app-mini-guild-icon
                className={cx![FLX, styles::miniGuildIcon, styles::miniGuildIconWithInitials]}
                data-flx="app.sidebar-nav.guild-folder-item.mini-guild-icon.mini-guild-icon--2"
            >
                <GuildAcronym name={&guild.name} dataFlx={Some("app.sidebar-nav.guild-folder-item.mini-guild-icon.acronym".into())} />
            </flx-app-mini-guild-icon>
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(get_folder_color(Some(0xff), false), "#0000ff");
        assert_eq!(get_folder_color(Some(0), false), "var(--brand-primary-light)");
        assert_eq!(get_folder_color(None, true), "var(--brand-primary)");
    }
}
