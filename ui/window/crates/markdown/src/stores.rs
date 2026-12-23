// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsConstants.tsx (names and pictures of the tabs),
// app/hooks/{useShouldAnimate,useAnimatedMediaPlayback,useSaveData}.ts and
// expressions/utils/{EmojiUtils,CustomEmojiImageUrl}.ts

//! The answers of [`Lookup`] from the window's stores.

use crate::lookup::{AppLink, Channel, Emoji, Guild, Lookup, Role, Settings};
use crate::text::parse_cache::parse_markdown_content;
use crate::text::plaintext::{render_ast_to_plaintext, PlaintextOptions};
use markdown_ast::MarkdownContext;
use base::{tr, Id, Permissions, Str};
use icons::*;
use rx::Obs;
use state::channel::channel_utils::{get_dm_display_name, get_name};
use state::guild::self_assignable_roles::should_show_self_assignable_roles_entry;
use state::messaging::media_proxy_utils::set_path_query_params;
use state::navigation::app_links::{self, AppPage, ChannelLink, UserSettingsLink};
use state::threads::thread_commands::load_threads_for_messages;
use state::user::avatar_utils::{get_emoji_url, get_guild_icon_url};
use state::user::locale_utils::get_current_locale;
use state::user::nickname_utils::get_nickname;
use state::*;
use ui::accessibility::accessibility_store::accessibility;
use ui::accessibility::AnimatedMediaKind;
use ui::utils::window_focus_interaction_guard::{is_unfocused_fully_interactive, on_window_hover_controls_change};
use view::prelude::*;

const TWEMOJI_VERSION: u32 = 2;

pub struct Stores;

/// Once at the start, after the stores.
pub fn start() {
    crate::lookup::fill(Stores);
    slots::PLAINTEXT_PREVIEW.fill(|preview: slots::PlaintextPreview| {
        let options = PlaintextOptions {
            channel_id: Some(preview.channel_id),
            preserve_markdown: !preview.spoken,
            hide_spoilers: true,
            hidden_spoiler_text: preview.spoken.then(|| tr!("spoiler")),
            include_emoji_names: true,
            mention_channels: Some(preview.mention_channels),
            ..Default::default()
        };
        render_ast_to_plaintext(&parse_markdown_content(&preview.content, MarkdownContext::StandardWithoutJumbo), &options).into()
    });
}

impl Lookup for Stores {
    fn settings(&self) -> Settings {
        let settings = user_settings();
        Settings {
            locale: get_current_locale(),
            regional_format: settings.regional_format(),
            time_format: settings.time_format(),
            timestamp_format: settings.timestamp_format(),
            message_display_compact: settings.get_message_display_compact(),
            render_spoilers: settings.render_spoilers(),
        }
    }
    fn user_name(&self, user: Id, guild: Option<Id>, channel: Option<Id>) -> Option<Str> {
        Some(get_nickname(&*users().get_user(user)?, guild, channel))
    }
    fn channel(&self, id: Id) -> Option<Channel> {
        let channel = channels().get_channel(id)?;
        let name = match &channel.name {
            _ if channel.is_private() => get_dm_display_name(&channel),
            Some(name) => name.clone(),
            None => get_name(&channel),
        };
        Some(Channel { id, kind: channel.kind, name, guild_id: channel.guild_id })
    }
    fn role(&self, guild: Id, role: Id) -> Option<Role> {
        let role = guilds().get_guild_role(guild, role)?;
        Some(Role { name: role.name.clone(), color: role.color })
    }
    fn selected_guild(&self) -> Option<Id> {
        selected_guild().selected_guild_id()
    }
    fn emoji(&self, emoji: Id) -> Option<Emoji> {
        let emoji = state::emoji().get_emoji_by_id(emoji)?;
        Some(Emoji { id: emoji.id?, guild_id: emoji.guild_id, name: emoji.name.clone(), animated: emoji.animated })
    }
    fn can_manage_messages(&self, channel: Id) -> bool {
        permission().can(Permissions::MANAGE_MESSAGES, permissions::permission::On::Channel(channel))
    }
    fn guild(&self, id: Id) -> Option<Guild> {
        let guild = guilds().get_guild(id)?;
        let icon_url = Some(get_guild_icon_url(id, guild.icon.as_deref(), false, None)).filter(|url| !url.is_empty());
        Some(Guild { id, name: guild.name.clone(), icon_url })
    }
    fn mentions_thread(&self, channel: &Channel) -> bool {
        thread_guilds().is_active(channel.guild_id)
            && channels().get_channel(channel.id).is_some_and(|known| {
                if known.is_thread() { channel_threads().get_thread(channel.id).is_some() } else { known.is_thread_only() }
            })
    }
    fn has_roles_page(&self, guild: Id) -> bool {
        guilds().get_guild(guild).is_some_and(|guild| should_show_self_assignable_roles_entry(&guild))
    }
    fn animates_emojis(&self, message_hovered: bool) -> bool {
        if !playback_allowed() || saves_data() {
            return false;
        }
        let still = accessibility().use_reduced_motion()
            && !accessibility().is_animation_kept_under_reduced_motion(AnimatedMediaKind::Emoji);
        message_hovered || (!still && user_settings().get_animate_emoji())
    }
    fn unicode_emoji_url(&self, code_points: &str) -> Option<Str> {
        let origin = runtime_config().get_snapshot_or_null()?.static_cdn_endpoint.clone();
        let origin = origin.trim_end_matches('/');
        (!code_points.is_empty()).then(|| format!("{origin}/emoji/{code_points}.svg?v={TWEMOJI_VERSION}").into())
    }
    fn custom_emoji_url(&self, emoji: &str, animated: bool, size: u32) -> Option<Str> {
        let url = get_emoji_url(Id::parse(emoji)?, animated, None);
        Some(set_path_query_params(&url, &[("size", Some(size.to_string()))]))
    }
    fn app_link(&self, url: &str) -> Option<AppLink> {
        if let Some(link) = app_links::parse_user_settings_link(url) {
            return Some(settings_link(link));
        }
        if let Some(page) = app_links::parse_app_page_link(url) {
            let (label, icon) = match page {
                AppPage::Discovery => (tr!("Explore"), CompassIcon::ICON),
                AppPage::Plutonium => (premium_name(), AtomIcon::ICON),
                AppPage::Favorites => (tr!("Favourites"), StarIcon::ICON),
                AppPage::DirectMessages => (tr!("Direct messages"), ChatsCircleIcon::ICON),
            };
            return Some(AppLink::Page { label, icon });
        }
        let ChannelLink { guild, channel, message } = app_links::parse_channel_link(url)?;
        Some(AppLink::Jump {
            scope: guild.unwrap_or(Id::ME).to_string().into(),
            channel: channel.to_string().into(),
            message: message.map(|message| message.to_string().into()),
        })
    }
    fn want_channel(&self, guild: &str, channel: &str) {
        let (guild, Some(channel)) = (Id::parse(guild), Id::parse(channel)) else { return };
        view::spawn(async move { load_threads_for_messages(&[(channel, guild)]).await });
    }
    fn hides_link(&self, url: &str) -> bool {
        streamer_mode().should_hide_invite_links() && app_links::find_invite(url).is_some()
    }
    fn trusts(&self, host: &str) -> bool {
        trusted_domain().is_trusted_domain(host)
    }
}

fn premium_name() -> Str {
    let product = runtime_config().product_name();
    let product = if product.trim().is_empty() { "Fluxer" } else { product.trim() };
    format!("{product} Plutonium").into()
}

/// The section's name is missing until the settings have their list of sections; then the pill says only the tab.
fn settings_link(link: UserSettingsLink) -> AppLink {
    let weight = if matches!(link.tab, Some("language" | "applications" | "embed_debugger")) { Weight::Bold } else { Weight::Fill };
    let (tab, icon) = match link.tab {
        None => (tr!("User settings"), Some(GearIcon::ICON)),
        Some(tab) => tab_look(tab).map_or((Str::EMPTY, None), |(label, icon)| (label, Some(icon))),
    };
    AppLink::Settings { tab, section: None, icon, weight }
}

fn tab_look(tab: &str) -> Option<(Str, IconRef)> {
    Some(match tab {
        "my_profile" => (tr!("Profile"), UserIcon::ICON),
        "account_security" => (tr!("Account"), ShieldIcon::ICON),
        "privacy_safety" => (tr!("Privacy"), EyeSlashIcon::ICON),
        "linked_accounts" => (tr!("Connections"), UserListIcon::ICON),
        "plutonium" => (premium_name(), AtomIcon::ICON),
        "subscriptions" => (tr!("Subscriptions"), ArrowsClockwiseIcon::ICON),
        "operator_pass" => ("Operator Pass".into(), TicketIcon::ICON),
        "gift_inventory" => (tr!("Gifts"), GiftIcon::ICON),
        "payments" => (tr!("Payments"), ReceiptIcon::ICON),
        "appearance" => (tr!("Appearance"), PaintBrushIcon::ICON),
        "themes" => (tr!("Themes"), SwatchesIcon::ICON),
        "notifications" => (tr!("Notifications"), BellIcon::ICON),
        "chat_settings" => (tr!("Chat"), ChatCircleIcon::ICON),
        "voice_video" => (tr!("Voice & video"), MicrophoneIcon::ICON),
        "accessibility" => (tr!("Accessibility"), PersonSimpleCircleIcon::ICON),
        "language" => (tr!("Language"), TranslateIcon::ICON),
        "keybinds" => (tr!("Keybinds"), KeyboardIcon::ICON),
        "desktop_settings" => (desktop_name(), DesktopIcon::ICON),
        "advanced_settings" => (tr!("Advanced"), GearIcon::ICON),
        "applications" => (tr!("Applications"), CodeIcon::ICON),
        "embed_debugger" => (tr!("Embed debugger"), CodeIcon::ICON),
        "component_gallery" => (tr!("Design system"), PaletteIcon::ICON),
        _ => return None,
    })
}

fn desktop_name() -> Str {
    let agent = dom::window().navigator().user_agent().unwrap_or_default();
    match () {
        () if agent.contains("Windows") => tr!("Windows app"),
        () if agent.contains("Mac") => tr!("macOS app"),
        () if agent.contains("Linux") => tr!("Linux app"),
        () => tr!("Desktop app"),
    }
}

fn saves_data() -> bool {
    let get = |from: &JsValue, key: &str| js_sys::Reflect::get(from, &key.into()).unwrap_or_default();
    get(&get(&dom::window().navigator(), "connection"), "saveData").is_truthy()
}

fn playback_allowed_now() -> bool {
    let document = dom::document();
    !document.hidden() && (document.has_focus().unwrap_or(true) || is_unfocused_fully_interactive())
}

/// Moving pictures stand still while the window is behind others.
fn playback_allowed() -> bool {
    struct Playback {
        allowed: Obs<bool>,
        _listeners: [Listener; 4],
    }
    thread_local! {
        static PLAYBACK: Playback = {
            let update = || PLAYBACK.with(|playback| playback.allowed.set(playback_allowed_now()));
            Playback {
                allowed: Obs::new(playback_allowed_now()),
                _listeners: [
                    Listener::new(&dom::window(), "focus", move |_: web::Event| update()),
                    Listener::new(&dom::window(), "blur", move |_: web::Event| update()),
                    Listener::new(&dom::document(), "visibilitychange", move |_: web::Event| update()),
                    on_window_hover_controls_change(update),
                ],
            }
        };
    }
    PLAYBACK.with(|playback| playback.allowed.get())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire;

    #[test]
    fn names_come_from_the_stores() {
        let guild = r##"{"id":"5","name":"Home","owner_id":"1","properties":{"id":"5","name":"Home","owner_id":"1"},
            "channels":[{"id":"30","type":0,"name":"general","guild_id":"5"}],
            "roles":[{"id":"5","name":"@everyone","color":0,"permissions":"0","position":0},{"id":"20","name":"Red","color":255,"permissions":"0","position":1}],
            "members":[]}"##;
        let guild: wire::GuildReady = serde_json::from_str(guild).unwrap();
        guilds().handle_gateway_ready(std::slice::from_ref(&guild));
        channels().handle_guild_create(&guild);
        users().cache_users([&serde_json::from_str::<wire::User>(r#"{"id":"41","username":"u","global_name":"Global"}"#).unwrap()]);
        assert_eq!(Stores.guild(Id(5)), Some(Guild { id: Id(5), name: "Home".into(), icon_url: None }));
        assert_eq!(Stores.role(Id(5), Id(20)), Some(Role { name: "Red".into(), color: 255 }));
        assert_eq!(Stores.channel(Id(30)), Some(Channel { id: Id(30), kind: 0, name: "general".into(), guild_id: Some(Id(5)) }));
        assert_eq!(Stores.user_name(Id(41), Some(Id(5)), None), Some("Global".into()));
        assert_eq!((Stores.user_name(Id(42), None, None), Stores.channel(Id(31)), Stores.role(Id(5), Id(21))), (None, None, None));
        assert!(!Stores.can_manage_messages(Id(30)));
        assert_eq!(Stores.settings().locale, "en-US");
    }
}
