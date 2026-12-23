// SPDX-License-Identifier: AGPL-3.0-or-later

//! The texts of `gallery/texts/markdown.json`, one scene for each entry.

use base::Id;
use css::Markup as styles;
use icons::{ChatsCircleIcon, PaintBrushIcon, StarIcon, TranslateIcon, Weight};
use markdown::lookup::{AppLink, Channel, Emoji, Guild, Lookup, Role, Settings};
use markdown::render::SpoilerSyncProvider;
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use serde::Deserialize;
use state::slots;
use std::collections::BTreeMap;
use view::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    context: u8,
    still: bool,
    #[serde(default)]
    sync: bool,
    #[serde(default)]
    no_card: bool,
    texts: Vec<String>,
}

thread_local! {
    static ALL: BTreeMap<String, Entry> =
        serde_json::from_str(include_str!("../../../gallery/texts/markdown.json")).expect("texts of the gallery");
}

pub fn names() -> Vec<String> {
    ALL.with(|all| all.keys().cloned().collect())
}

const GUILD: Id = Id(5000000000000000001);

fn origin() -> String {
    dom::window().location().origin().unwrap_or_default()
}

struct Known;
impl Lookup for Known {
    fn settings(&self) -> Settings {
        Settings { locale: "en-US".into(), ..Settings::default() }
    }
    fn user_name(&self, user: Id, _: Option<Id>, _: Option<Id>) -> Option<Str> {
        (user == Id(1000000000000000001)).then_some(Str::Static("Alex"))
    }
    fn channel(&self, id: Id) -> Option<Channel> {
        let (kind, name) = match id {
            Id(3000000000000000001) => (0, "general"),
            Id(3000000000000000002) => (4, "Rooms"),
            _ => return None,
        };
        Some(Channel { id, kind, name: name.into(), guild_id: Some(GUILD) })
    }
    fn guild(&self, id: Id) -> Option<Guild> {
        (id == GUILD).then(|| Guild { id, name: "Home".into(), icon_url: None })
    }
    fn role(&self, _: Id, id: Id) -> Option<Role> {
        match id {
            Id(2000000000000000001) => Some(Role { name: "Red".into(), color: 0xc0392b }),
            Id(2000000000000000002) => Some(Role { name: "Grey".into(), color: 0 }),
            _ => None,
        }
    }
    fn emoji(&self, id: Id) -> Option<Emoji> {
        let (name, animated) = match id {
            Id(123456789012345678) => ("party", false),
            Id(223456789012345678) => ("dance", true),
            _ => return None,
        };
        Some(Emoji { id, guild_id: Some(GUILD), name: name.into(), animated })
    }
    fn unicode_emoji_url(&self, code_points: &str) -> Option<Str> {
        Some(format!("{}/static/emoji/{code_points}.svg?v=2", origin()).into())
    }
    fn custom_emoji_url(&self, id: &str, animated: bool, size: u32) -> Option<Str> {
        let animated = if animated { "animated=true&" } else { "" };
        Some(format!("{}/media/emojis/{id}.webp?{animated}size={size}", origin()).into())
    }
    fn app_link(&self, url: &str) -> Option<AppLink> {
        let tab = |tab: &'static str, icon, weight| {
            Some(AppLink::Settings { tab: tab.into(), section: None, icon: Some(icon), weight })
        };
        match url {
            "fluxer://settings/user?tab=appearance" => return tab("Appearance", PaintBrushIcon::ICON, Weight::Fill),
            "fluxer://settings/user?tab=language" => return tab("Language", TranslateIcon::ICON, Weight::Bold),
            "fluxer://channels/@favorites" => {
                return Some(AppLink::Page { label: "Favourites".into(), icon: StarIcon::ICON });
            }
            "https://web.fluxer.app/channels/@me" => {
                return Some(AppLink::Page { label: "Direct messages".into(), icon: ChatsCircleIcon::ICON });
            }
            _ => {}
        }
        let mut place = url.strip_prefix("https://web.fluxer.app/channels/")?.split('/').map(|part| Str::from(part.to_owned()));
        Some(AppLink::Jump { scope: place.next()?, channel: place.next()?, message: place.next() })
    }
}

/// What a popout adds to what it belongs to.
pub(crate) fn with_popout(child: Node) -> Node {
    child.with_attrs(Attrs::new().set("aria-expanded", false).set("aria-haspopup", true))
}

fn text_channel_icon(asked: slots::ChannelIcon) -> Node {
    let size = asked.size.unwrap_or("256".into());
    jsx! {
        <svg width={size.clone()} height={size} viewBox="0 0 256 256" fill="none" xmlns="http://www.w3.org/2000/svg" className={asked.class_name} aria-hidden={true} data-flx={asked.data_flx}>
            <path fill="currentColor" fillRule="evenodd" d="M164.193 37.8536c1.186-6.5205 7.433-10.8456 13.953-9.6602 6.521 1.1856 10.846 7.4327 9.661 13.9531L180.197 84H224c6.627 0 12 5.3726 12 12 0 6.627-5.373 12-12 12h-48.167l-7.272 40H208c6.627 0 12 5.373 12 12s-5.373 12-12 12h-43.803l-8.39 46.147c-1.186 6.52-7.433 10.845-13.953 9.66-6.521-1.186-10.846-7.433-9.661-13.953l7.61-41.854h-39.606l-8.3904 46.147c-1.1856 6.52-7.4327 10.845-13.9531 9.66-6.5204-1.186-10.8455-7.433-9.6601-13.953L75.8027 172H32c-6.6274 0-11.9999-5.373-12-12 0-6.627 5.3726-12 12-12h48.167l7.2725-40H48c-6.6274 0-11.9999-5.373-12-12 0-6.6274 5.3726-12 12-12h43.8027l8.3903-46.1464c1.186-6.5205 7.433-10.8456 13.953-9.6602 6.521 1.1856 10.846 7.4327 9.661 13.9531L116.197 84h39.606zM104.561 148h39.606l7.272-40h-39.606z" clipRule="evenodd" data-flx="ui.icons.text-channel-icon.path" />
        </svg>
    }
}

/// Answers for names, links and what other areas draw.
pub fn fill() {
    markdown::lookup::fill(Known);
    slots::EMOJI_POPOUT.fill(|asked| {
        jsx! { <ui::FocusRing offset={-2.0}>{with_popout(asked.child)}</ui::FocusRing> }
    });
    slots::IN_APP_LINK.fill(|link| {
        let inside = ["fluxer://", "https://web.fluxer.app/"].iter().any(|start| link.url.starts_with(start));
        inside.then(|| Callback::new(|()| ()))
    });
    slots::USER_POPOUT.fill(|asked| with_popout(asked.child));
    slots::CHANNEL_ICON.fill(text_channel_icon);
}

#[component]
pub fn Texts(name: Str) -> Node {
    use_memo((), fill);
    ALL.with(|all| {
        let Some(texts) = all.get(&*name) else { return Node::Empty };
        let context = match texts.context {
            0 => MarkdownContext::StandardWithJumbo,
            1 => MarkdownContext::RestrictedInlineReply,
            2 => MarkdownContext::RestrictedUserBio,
            3 => MarkdownContext::RestrictedEmbedDescription,
            4 => MarkdownContext::StandardWithoutJumbo,
            _ => MarkdownContext::RestrictedInlinePreview,
        };
        let options = MarkdownOptions {
            disable_interactions: texts.still,
            disable_emoji_info_card: texts.no_card,
            guild_id: Some(GUILD),
            ..MarkdownOptions::of(context)
        };
        let row = |text: &String| jsx! {
            <div className={styles::markup}><SafeMarkdown content={Str::from(text)} options={options.clone()} /></div>
        };
        let rows: Vec<Node> = texts.texts.iter().map(row).collect();
        if texts.sync { jsx! { <SpoilerSyncProvider>{rows}</SpoilerSyncProvider> } } else { Node::fragment(rows) }
    })
}

/// The same people and channels, for pages that show messages too.
pub fn use_known() {
    use_memo((), fill);
}
