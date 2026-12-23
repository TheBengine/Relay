// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/skeleton/ShellHint.ts
// and app/hooks/useSkeletonLayoutMemoryCapture.ts

//! What the grey window at the next start needs to look like this one: how many communities there are, how long
//! the names of the channels are. A script in the page reads it (`scripts/page.py`), before the window is loaded.

use super::measure::{all, count, first, height, text_width, width};
use super::rail_hint;
use crate::layout::nagbars::nagbar_tones::{self, NagbarTone};
use base::Id;
use host::storage::{keys, raw};
use serde_json::{json, Value};
use state::{channels, guilds, member_list, privacy_preferences, runtime_config, user_settings, Channel};
use ui_base::accessibility::accessibility;
use view::prelude::*;

const VERSION: u32 = 4;
const MEMBER_LIST_FIT_MIN_WIDTH_PX: f64 = 1024.0;
const DEFAULT_COMPACT_TIMESTAMP_WIDTH_PX: u32 = 56;
/// The places of the tones in the source's `NagbarToneKind`.
const TONES: [(NagbarTone, u32); 6] = [
    (nagbar_tones::NEUTRAL, 0),
    (nagbar_tones::MAINTENANCE, 1),
    (nagbar_tones::BRAND, 5),
    (nagbar_tones::VOICE, 10),
    (nagbar_tones::STREAMER, 13),
    (nagbar_tones::ENCODER, 14),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Chat,
    Friends,
    Other,
}

/// `resolveSkeletonShell`: the list at the side and what stands beside it; `None` for pages without the bar.
fn shell(pathname: &str) -> Option<(&'static str, Page)> {
    let sidebar = if runtime_config().direct_messages_disabled() { "none" } else { "dm" };
    let home = || if runtime_config().friends_disabled() { Page::Other } else { Page::Friends };
    let mut parts = pathname.strip_prefix("/channels/").into_iter().flat_map(|rest| rest.split('/'));
    match (pathname, parts.next(), parts.next()) {
        ("/you" | "/notifications", ..) => None,
        _ if pathname.starts_with("/users/") => None,
        ("/bookmarks" | "/mentions", ..) => Some((sidebar, Page::Other)),
        (_, Some("@explore" | "@discover"), _) => Some(("discovery", Page::Other)),
        (_, Some("@me"), Some(_)) => Some((sidebar, Page::Chat)),
        (_, Some("@favorites"), None) => Some(("guild", Page::Other)),
        (_, Some("@favorites"), Some(_)) => Some(("guild", Page::Chat)),
        (_, Some(root), page) if !root.starts_with('@') => {
            Some(("guild", if matches!(page, Some("members" | "roles")) { Page::Other } else { Page::Chat }))
        }
        _ => Some((sidebar, home())),
    }
}

fn channel_kind(channel: Option<&Channel>, pathname: &str) -> u32 {
    match channel {
        Some(channel) if channel.is_dm() => 2,
        Some(channel) if channel.is_group_dm() => 3,
        Some(channel) if channel.is_personal_notes() => 4,
        Some(channel) if channel.is_voice_like() => 1,
        None if pathname.starts_with("/channels/@me") => 2,
        _ => 0,
    }
}

/// `encodeGuildChannelGroups`: for each group whether it has a heading, how wide that is, and its channels' names.
fn channel_groups() -> Vec<Value> {
    let mut remaining = 64;
    let group = |group: web::Element| {
        let heading = first(&group, "app.channel-item-content.category-name");
        let names = all(&group, "app.channel-item-content.channel-name");
        let names: Vec<u32> = names.iter().take(remaining).map(|name| text_width(Some(name))).collect();
        remaining -= names.len();
        json!([u32::from(heading.is_some()), text_width(heading.as_ref()), names])
    };
    all(&dom::document(), "app.channel-list-content.channel-group").into_iter().take(16).map(group).collect()
}

/// `encodeMemberGroups`: how many are in each group and how wide its heading is.
fn member_groups() -> Vec<Value> {
    let group = |heading: web::Element| {
        let count = first(&heading, "channel.member-list-group-header.count").and_then(|count| count.text_content());
        let digits: String = count.unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
        json!([digits.parse::<u32>().unwrap_or(0).min(50), text_width(Some(&heading))])
    };
    all(&dom::document(), "channel.member-list-group-header").into_iter().take(8).map(group).collect()
}

fn nagbars() -> Vec<[u32; 3]> {
    let row = |bar: web::Element| {
        let color = bar.dyn_ref::<HtmlElement>().and_then(|bar| bar.style().get_property_value("--nagbar-background-color").ok());
        let tone = TONES.into_iter().find(|(tone, _)| Some(&*tone.background_color) == color.as_deref().map(str::trim));
        let has = |name| u32::from(first(&bar, name).is_some());
        [tone.map_or(0, |(_, place)| place), has("app.nagbar-content.actions"), has("app.nagbar.dismiss-button")]
    };
    let Some(bars) = first(&dom::document(), "app.app-layout.nagbar-container.container") else { return Vec::new() };
    let bars = bars.query_selector_all(&format!(".{}", css::Nagbar::nagbar));
    let bars = bars.map(|bars| (0..bars.length()).filter_map(|at| bars.item(at)?.dyn_into().ok()).collect::<Vec<_>>());
    bars.unwrap_or_default().into_iter().take(3).map(row).collect()
}

/// None, across the header or below it, and a thousand times width to height.
fn banner(guild: Option<Id>) -> (u32, u32) {
    let guild = guild.and_then(|id| guilds().get_guild(id));
    let Some(guild) = guild.filter(|guild| guild.banner.is_some()) else { return (0, 1778) };
    let detached = guild.has_feature(base::constants::guild_constants::guild_features::DETACHED_BANNER);
    let ratio = match (guild.banner_width, guild.banner_height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => {
            shared::use_guild_banner_presentation::clamp_wide_asset_aspect_ratio(f64::from(width) / f64::from(height))
        }
        _ => 16.0 / 9.0,
    };
    (if detached { 2 } else { 1 }, (ratio * 1000.0).round().clamp(250.0, 8000.0) as u32)
}

fn sizes(hint: &mut Value, sidebar: &str) {
    let document = dom::document();
    let flag = |name: &str| u32::from(first(&document, name).is_some());
    let settings = accessibility();
    let is_compact = user_settings().get_message_display_compact();
    let timestamp = document.query_selector(&format!(".{}", css::Message::messageTimestampCompact)).ok().flatten();
    let actions = [
        settings.show_gif_button() && runtime_config().gif_enabled(),
        settings.show_memes_button(),
        settings.show_stickers_button(),
        settings.show_emoji_button(),
        settings.show_message_send_button(),
    ];
    let voice = first(&document, "app.user-area.user-area-inner.voice-connection-wrapper");
    let mut add = |name: &str, value: Value| hint[name] = value;
    add("co", json!(actions.iter().filter(|is_shown| **is_shown).count()));
    add("com", json!(1 + u32::from(settings.show_emoji_button())));
    add("cdv", json!(u32::from(settings.show_message_send_button())));
    add("pc", json!(u32::from(is_compact)));
    add("pg", json!(settings.message_gutter().round() as u32));
    add("pf", json!(settings.font_size().round() as u32));
    add("ps", json!(settings.message_group_spacing_value(is_compact).round() as u32));
    add("pa", json!(u32::from(settings.show_user_avatars_in_compact_mode())));
    add("pt", json!(timestamp.map_or(DEFAULT_COMPACT_TIMESTAMP_WIDTH_PX, |time| width(Some(&time)).min(256))));
    let messages = first(&document, "channel.channel-chat-layout.container");
    let messages = messages.and_then(|chat| first(&chat, "ui.scroller.group"));
    add("pv", json!(height(messages.as_ref())));
    add("nr", json!(nagbars()));
    add("vh", json!(height(voice.as_ref()).min(512)));
    add("vc", json!(u32::from(voice.is_some())));
    add("gm", json!(flag("app.channel-list-content.guild-page-row.members-section")));
    add("gr", json!(flag("app.channel-list-content.guild-page-row.roles-section")));
    add("gn", json!(text_width(first(&document, "app.guild-header.guild-name").as_ref())));
    if sidebar == "guild" {
        add("gl", json!(channel_groups()));
    }
    if sidebar == "dm" {
        let rows = all(&document, "channel.direct-message.dm-list-item.dm-item-info--2");
        let has_subtext: Vec<u32> = rows.iter().take(40).map(|row| u32::from(row.child_element_count() > 1)).collect();
        add("sr", json!(has_subtext.len()));
        add("sb", json!(has_subtext));
        let notes = u32::from(runtime_config().personal_notes_enabled());
        add("sam", json!(u32::from(!runtime_config().friends_disabled()) | notes << 1));
    }
    if first(&document, "channel.member-list-container.member-list-container").is_some() {
        add("mem", json!(member_groups()));
    }
}

fn chat(hint: &mut Value, pathname: &str, is_chat: bool) {
    let document = dom::document();
    let id = pathname.split('/').nth(3).filter(|_| is_chat).unwrap_or_default();
    let channel = id.parse::<Id>().ok().and_then(|id| channels().get_channel(id));
    let kind = channel_kind(channel.as_deref(), pathname);
    let page_width = dom::window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or(0.0);
    let fits_members = is_chat && page_width >= MEMBER_LIST_FIT_MIN_WIDTH_PX && !matches!(kind, 2 | 4);
    let shows_members = fits_members && member_list().is_members_visible(channel.as_ref().map(|channel| channel.id), kind == 1);
    let has_search = first(&document, "channel.channel-view.channel-view-scaffold.member-list-divider").is_none();
    let has_topic = kind < 2 && channel.as_ref().is_some_and(|channel| channel.topic.as_ref().is_some_and(|topic| !topic.is_empty()));
    let topic = first(&document, "channel.channel-header.topic-button.push");
    let names = ["channel.channel-header.channel-name--8", "channel.channel-header.dm-name-wrapper--2", "channel.channel-header.dm-name-wrapper--3"];
    let name = names.iter().find_map(|name| first(&document, name));
    let slots = count("channel.channel-header.overflow-slot.");
    let favorites = u32::from(accessibility().show_favorites());
    let mut add = |name: &str, value: Value| hint[name] = value;
    add("cid", json!(id.chars().take(32).collect::<String>()));
    add("ch", json!(kind));
    add("ct", json!(u32::from(has_topic)));
    add("cnw", json!(width(name.as_ref())));
    add("ctw", json!(if has_topic { text_width(topic.as_ref()) } else { 0 }));
    add("cda", if name.is_some() { json!(slots.min(8)) } else { json!(-1) });
    add("cma", if name.is_some() { json!(favorites + if kind < 2 { 2 } else { u32::from(kind < 4) * 2 }) } else { json!(-1) });
    add("cfv", json!(favorites));
    add("ml", json!(u32::from(shows_members && !has_search)));
}

fn make() -> Option<Value> {
    let pathname = dom::window().location().pathname().ok()?;
    let (sidebar, page) = shell(&pathname)?;
    let guild = pathname.split('/').nth(2).filter(|_| sidebar == "guild").and_then(|id| id.parse::<Id>().ok());
    let (placement, ratio) = banner(guild);
    let sidebar_width = ui_base::state::sidebar_width::sidebar_width().width();
    let mut hint = json!({
        "v": VERSION,
        "t": base::time::now(),
        "p": pathname.chars().take(256).collect::<String>(),
        "a": raw::get(keys::AUTH_ACCOUNT_KEY).unwrap_or_default().chars().take(256).collect::<String>(),
        "mo": 0, "ua": 0, "fs": 0, "mr": 0, "ms": 0, "mn": 0, "cst": 0, "cuv": 0, "gd": 0, "sr": 0, "sam": 0, "ss": 1,
        "sw": sidebar_width.map_or(0, |width| width as u32),
        "sv": sidebar,
        "ck": if page == Page::Chat { "chat" } else { "other" },
        "cb": u32::from(page == Page::Friends),
        "gb": placement,
        "ga": ratio,
        "fa": u32::from(privacy_preferences().get_show_active_now()),
        "fn": [],
    });
    rail_hint::add(&mut hint, &pathname);
    chat(&mut hint, &pathname, page == Page::Chat);
    sizes(&mut hint, sidebar);
    Some(hint)
}

/// `writeShellHint`. Nothing is kept while nobody is signed in.
pub fn write() {
    if raw::get(keys::GATEWAY_PREBOOT_SESSION).as_deref() != Some("1") {
        return;
    }
    if let Some(hint) = rx::untracked(make) {
        raw::set(keys::SHELL_HINT, Some(&hint.to_string()));
    }
}

/// `useSkeletonLayoutMemoryCapture`: written when the window rests, and before it goes away.
pub fn install() {
    let is_live = || state::initialization().is_ready();
    let write_soon = || {
        view::spawn(async {
            let _ = super::js::idle().await;
            write();
        });
    };
    if rx::untracked(is_live) {
        write_soon();
    }
    rx::reaction(is_live, move |live, _| if live { write_soon() }).forever();
    let write_live = |_: web::Event| {
        if rx::untracked(|| state::initialization().is_ready()) {
            write();
        }
    };
    for name in ["pagehide", "beforeunload"] {
        Listener::new(&dom::window(), name, write_live).forever();
    }
    Listener::new(&dom::document(), "visibilitychange", move |event| {
        if dom::document().hidden() {
            write_live(event);
        }
    })
    .forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_have_their_shells() {
        assert_eq!(shell("/channels/5/7"), Some(("guild", Page::Chat)));
        assert_eq!(shell("/channels/5/members"), Some(("guild", Page::Other)));
        assert_eq!(shell("/channels/@me"), Some(("dm", Page::Friends)));
        assert_eq!(shell("/channels/@me/7"), Some(("dm", Page::Chat)));
        assert_eq!(shell("/channels/@favorites"), Some(("guild", Page::Other)));
        assert_eq!(shell("/you"), None);
    }
}
