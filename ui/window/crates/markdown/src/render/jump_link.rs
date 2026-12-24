// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/LinkRenderer.tsx

//! Links to places in the window, drawn as pills: a channel or message, a page, a settings tab.

use super::mention::channel_icon;
use crate::guild_acronym::GuildAcronym;
use crate::lookup::{lookup, AppLink, Channel, Guild};
use crate::external_url::open_external_url;
use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::{DirectionalIcons, Markup as styles, MessageJumpLink as pill};
use icons::{CaretRightIcon, ChatTeardropIcon, Icon, IconRef, LockIcon, Weight};
use state::slots::{self, OpenChannel};
use view::prelude::*;

/// What every pill is: a button, or plain text where nothing can be pressed.
#[component]
fn Pill(
    url: Str,
    interactive: bool,
    data_flx: &'static str,
    aria_label: Str,
    role_description: Str,
    on_press: Callback,
    children: Node,
) -> Node {
    let click = move |e: MouseEvent| {
        if interactive {
            e.prevent_default();
            e.stop_propagation();
            on_press.run();
        }
    };
    let middle_click = move |e: MouseEvent| {
        if interactive && e.button() == 1 {
            e.prevent_default();
            e.stop_propagation();
            open_external_url(&url);
        }
    };
    let attrs = Attrs::new()
        .set("data-flx", data_flx)
        .set("type", interactive.then_some("button"))
        .set("class", cx![styles::mention, (interactive, styles::interactive), pill::jumpLinkButton])
        .on("click", click)
        .on("auxclick", middle_click)
        .set("aria-label", aria_label)
        .set("aria-roledescription", interactive.then_some(role_description))
        .set("tabindex", if interactive { 0 } else { -1 });
    Node::element(if interactive { "button" } else { "span" }, None, attrs, vec![children])
}

fn name(flx: &'static str, text: Str) -> Node {
    jsx! { <span className={pill::name} data-flx={flx}>{text}</span> }
}

fn part(flx: &'static str, icon: Node, name: Node) -> Node {
    jsx! { <span className={pill::part} data-flx={flx}>{icon}{name}</span> }
}

fn divider(flx: &'static str, caret_flx: &'static str) -> Node {
    jsx! {
        <span className={pill::divider} aria-hidden="true" data-flx={flx}>
            <CaretRightIcon className={DirectionalIcons::mirrored} weight="bold" data-flx={caret_flx} />
        </span>
    }
}

fn guild_icon(guild: &Guild) -> Node {
    let style = guild.icon_url.as_ref().map(|url| style! { "--jump-link-guild-icon-image" => format!("url({url})") });
    jsx! {
        <span
            className={cx![pill::icon, pill::guildIcon]}
            style={style}
            aria-hidden="true"
            data-jump-link-guild-icon=""
            data-flx="messaging.markdown.renderers.link-renderer.compact-guild-mention-icon"
        >
            {guild.icon_url.is_none().then(|| jsx! {
                <GuildAcronym
                    name={guild.name.clone()}
                    dataFlx="messaging.markdown.renderers.link-renderer.compact-guild-mention-icon.acronym"
                />
            })}
        </span>
    }
}

fn is_private(channel: &Channel) -> bool {
    matches!(channel.kind, channel_types::DM | channel_types::GROUP_DM | channel_types::DM_PERSONAL_NOTES)
}

fn jump(channel: Channel, message: Option<Id>, back: (Option<Id>, Option<Id>), url: Str, interactive: bool) -> Node {
    let guild = channel.guild_id.and_then(|guild| lookup().guild(guild));
    let label = guild.as_ref().map_or(&channel.name, |guild| &guild.name);
    let shows_channel = message.is_none() && channel.guild_id.is_some();
    let aria_label = match (message.is_some(), label.is_empty()) {
        (true, false) => tr!("Jump to the message in {labelText}", labelText = &**label),
        (true, true) => tr!("Jump to the linked message"),
        (false, false) => tr!("Jump to {labelText}", labelText = &**label),
        (false, true) => tr!("Jump to the linked channel"),
    };
    let leading = if let Some(guild) = &guild {
        part(
            "messaging.markdown.renderers.link-renderer.jump-link-mention.part--guild",
            guild_icon(guild),
            name("messaging.markdown.renderers.link-renderer.jump-link-mention.guild-name", guild.name.clone()),
        )
    } else if is_private(&channel) && channel.guild_id.is_none() && message.is_none() {
        part(
            "messaging.markdown.renderers.link-renderer.jump-link-mention.part--dm",
            channel_icon(
                Some(channel.id),
                channel.kind,
                pill::icon,
                "messaging.markdown.renderers.link-renderer.jump-link-mention.channel-icon",
            ),
            name("messaging.markdown.renderers.link-renderer.jump-link-mention.dm-name", channel.name.clone()),
        )
    } else {
        name("messaging.markdown.renderers.link-renderer.jump-link-mention.label", channel.name.clone())
    };
    let detail = if message.is_some() {
        jsx! {
            <ChatTeardropIcon
                className={pill::icon}
                weight="fill"
                data-flx="messaging.markdown.renderers.link-renderer.jump-link-mention.chat-teardrop-icon"
            />
        }
    } else {
        part(
            "messaging.markdown.renderers.link-renderer.jump-link-mention.part--channel",
            channel_icon(
                Some(channel.id),
                channel.kind,
                pill::icon,
                "messaging.markdown.renderers.link-renderer.jump-link-mention.channel-icon--2",
            ),
            name("messaging.markdown.renderers.link-renderer.jump-link-mention.channel-name", channel.name.clone()),
        )
    };
    let id = channel.id;
    let press = Callback::new(move |()| {
        slots::OPEN_CHANNEL.call(OpenChannel { channel: id, message, back, mention: false, shift: false })
    });
    jsx! {
        <Pill
            url={url}
            interactive={interactive}
            dataFlx="messaging.markdown.renderers.link-renderer.jump-link-mention.component.click"
            ariaLabel={aria_label}
            roleDescription={if message.is_some() { tr!("message link") } else { tr!("channel link") }}
            onPress={press}
        >
            {leading}
            {(message.is_some() || shows_channel).then(|| jsx! { <>
                {divider(
                    "messaging.markdown.renderers.link-renderer.jump-link-mention.divider",
                    "messaging.markdown.renderers.link-renderer.jump-link-mention.caret-right-icon",
                )}
                {detail}
            </> })}
        </Pill>
    }
}

fn inaccessible(url: Str, interactive: bool) -> Node {
    let text = tr!("No access");
    jsx! {
        <Pill
            url={url}
            interactive={interactive}
            dataFlx="messaging.markdown.renderers.link-renderer.inaccessible-jump-link-mention.component"
            ariaLabel={text.clone()}
            roleDescription={tr!("message link")}
            onPress={Callback::new(|()| slots::SHOW_ACCESS_DENIED.call(()))}
        >
            <LockIcon
                className={pill::icon}
                weight="fill"
                data-flx="messaging.markdown.renderers.link-renderer.inaccessible-jump-link-mention.lock-icon"
            />
            <span
                className={cx![pill::name, pill::noAccess]}
                data-flx="messaging.markdown.renderers.link-renderer.inaccessible-jump-link-mention.text"
            >
                {text}
            </span>
        </Pill>
    }
}

fn settings(tab: Str, section: Option<Str>, icon: Option<IconRef>, weight: Weight, url: Str, interactive: bool) -> Node {
    let section = section.filter(|section| !section.is_empty());
    let label = section.as_ref().map_or_else(|| tab.to_string(), |section| format!("{tab} > {section}"));
    let icon = icon.map(|icon| {
        jsx! {
            <Icon
                icon={icon}
                className={pill::icon}
                weight={weight}
                aria-hidden="true"
                data-flx="messaging.markdown.renderers.link-renderer.settings-jump-link-mention.tab-icon"
            />
        }
    });
    jsx! {
        <Pill
            url={url.clone()}
            interactive={interactive}
            dataFlx="messaging.markdown.renderers.link-renderer.settings-jump-link-mention.component.click"
            ariaLabel={tr!("Open {labelText} in settings", labelText = &*label)}
            roleDescription={tr!("settings link")}
            onPress={Callback::new(move |()| slots::OPEN_DEEP_LINK.call(url.clone()))}
        >
            <span
                className={pill::part}
                data-flx="messaging.markdown.renderers.link-renderer.settings-jump-link-mention.part--tab"
            >
                {icon}
                {name("messaging.markdown.renderers.link-renderer.settings-jump-link-mention.tab-name", tab)}
            </span>
            {section.map(|section| jsx! { <>
                {divider(
                    "messaging.markdown.renderers.link-renderer.settings-jump-link-mention.divider",
                    "messaging.markdown.renderers.link-renderer.settings-jump-link-mention.caret-right-icon",
                )}
                {name("messaging.markdown.renderers.link-renderer.settings-jump-link-mention.section-name", section)}
            </> })}
        </Pill>
    }
}

fn page(label: Str, icon: IconRef, url: Str, interactive: bool) -> Node {
    let icon = jsx! {
        <Icon
            icon={icon}
            className={pill::icon}
            weight="fill"
            aria-hidden="true"
            data-flx="messaging.markdown.renderers.link-renderer.app-page-jump-link-mention.icon"
        />
    };
    jsx! {
        <Pill
            url={url.clone()}
            interactive={interactive}
            dataFlx="messaging.markdown.renderers.link-renderer.app-page-jump-link-mention.component.click"
            ariaLabel={tr!("Open {labelText}", labelText = &*label)}
            roleDescription={tr!("page link")}
            onPress={Callback::new(move |()| slots::OPEN_DEEP_LINK.call(url.clone()))}
        >
            {part(
                "messaging.markdown.renderers.link-renderer.app-page-jump-link-mention.part",
                icon,
                name("messaging.markdown.renderers.link-renderer.app-page-jump-link-mention.name", label),
            )}
        </Pill>
    }
}

/// `back` is the message and channel this text stands in.
pub(super) fn draw(link: AppLink, back: (Option<Id>, Option<Id>), url: Str, interactive: bool) -> Node {
    match link {
        AppLink::Settings { tab, section, icon, weight } => settings(tab, section, icon, weight, url, interactive),
        AppLink::Page { label, icon } => page(label, icon, url, interactive),
        AppLink::Jump { channel, message, .. } => {
            match channel.parse().ok().and_then(|channel| lookup().channel(channel)) {
                Some(channel) => jump(channel, message.and_then(|message| message.parse().ok()), back, url, interactive),
                None => inaccessible(url, interactive),
            }
        }
    }
}
