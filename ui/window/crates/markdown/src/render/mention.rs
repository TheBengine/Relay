// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/MentionRenderer.tsx and MentionLabel.tsx

use super::Drawing;
use crate::lookup::{lookup, Channel};
use ui_base::utils::keyboard_utils::is_keyboard_activation_key;
use crate::text::command_name;
use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::{Markup as styles, MentionRenderer};
use icons::ShieldIcon;
use markdown_ast::MentionKind;
use state::slots::{self, ChannelIcon, ChannelMenu, OpenChannel, UserPopout};
use std::rc::Rc;
use ui::FocusRing;
use view::prelude::*;

/// Keeps the icon and the name on one line.
const ICON_LABEL_JOINER: &str = "\u{2060}";

fn label(icon: Option<Node>, text: impl IntoNode) -> Node {
    let joiner = icon.is_some().then(|| {
        jsx! { <span data-flx="messaging.markdown.renderers.mention-label.joiner">{ICON_LABEL_JOINER}</span> }
    });
    jsx! { <>
        {icon}
        {joiner}
        <span className={MentionRenderer::label} data-flx="messaging.markdown.renderers.mention-label.span">{text}</span>
    </> }
}

pub(super) fn channel_icon(channel: Option<Id>, kind: u32, class: &'static str, flx: &'static str) -> Node {
    slots::CHANNEL_ICON.call(ChannelIcon { channel, kind, class_name: class.into(), data_flx: flx.into(), size: None })
}

/// A mention nobody can press.
fn still(flx: &'static str, content: Node) -> Node {
    jsx! { <span className={styles::mention} data-flx={flx}>{content}</span> }
}

/// `on_activate` is told whether Shift was held.
#[component]
fn InteractiveMention(
    role_description: Str,
    on_activate: Callback<bool>,
    menu_open: Option<bool>,
    keeps_selection: bool,
    on_menu: Option<Callback<MouseEvent>>,
    children: Node,
) -> Node {
    let by_key = on_activate.clone();
    jsx! {
        <FocusRing offset={-2.0} data-flx="messaging.markdown.renderers.mention-renderer.interactive-mention.focus-ring">
            <span
                role="button"
                tabIndex={0}
                className={cx![styles::mention, styles::interactive]}
                aria-haspopup={menu_open.map(|_| "menu")}
                aria-expanded={menu_open}
                aria-roledescription={role_description}
                onMouseDown={move |e: MouseEvent| if keeps_selection && e.shift_key() { e.prevent_default() }}
                onClick={move |e: MouseEvent| {
                    e.stop_propagation();
                    on_activate.call(e.shift_key());
                }}
                onKeyDown={move |e: KeyboardEvent| {
                    if is_keyboard_activation_key(&e.key()) {
                        e.prevent_default();
                        e.stop_propagation();
                        by_key.call(e.shift_key());
                    }
                }}
                onContextMenu={on_menu}
                data-flx="messaging.markdown.renderers.mention-renderer.interactive-mention.button.stop-propagation"
            >
                {children}
            </span>
        </FocusRing>
    }
}

#[component]
fn InteractiveChannelMention(channel: Channel) -> Node {
    let open = use_state(|| false);
    let id = channel.id;
    let is_thread = matches!(
        channel.kind,
        channel_types::ANNOUNCEMENT_THREAD | channel_types::PUBLIC_THREAD | channel_types::PRIVATE_THREAD
    );
    let activate = Callback::new(move |shift| {
        slots::OPEN_CHANNEL.call(OpenChannel { channel: id, message: None, back: (None, None), mention: true, shift })
    });
    let menu = Callback::new(move |e: MouseEvent| {
        e.prevent_default();
        e.stop_propagation();
        let opened = Callback::new(move |is_open| open.set(is_open));
        slots::CHANNEL_MENU.call(ChannelMenu { channel: id, event: e.native().clone(), opened });
    });
    let icon = channel_icon(
        Some(id),
        channel.kind,
        MentionRenderer::channelIcon,
        "messaging.markdown.renderers.mention-renderer.interactive-channel-mention.channel-icon",
    );
    jsx! {
        <InteractiveMention
            roleDescription={tr!("channel link")}
            onActivate={activate}
            menuOpen={Some(open.get())}
            keepsSelection={is_thread}
            onMenu={Some(menu)}
        >
            {label(Some(icon), channel.name)}
        </InteractiveMention>
    }
}

fn roles_navigation(guild: Option<Id>, interactive: bool) -> Node {
    let icon = jsx! {
        <ShieldIcon
            weight="fill"
            className={MentionRenderer::channelIcon}
            data-flx="messaging.markdown.renderers.mention-renderer.roles-navigation-mention.shield-icon"
        />
    };
    let content = label(Some(icon), tr!("Roles"));
    let Some(guild) = guild.filter(|guild| interactive && lookup().has_roles_page(*guild)) else {
        return still("messaging.markdown.renderers.mention-renderer.roles-navigation-mention.span", content);
    };
    jsx! {
        <InteractiveMention
            roleDescription={tr!("roles page link")}
            onActivate={Callback::new(move |_| slots::OPEN_ROLES_PAGE.call(guild))}
        >
            {content}
        </InteractiveMention>
    }
}

/// `ColorUtils.int2rgb` and `int2rgba` for a colour that is not 0.
fn channels(color: u32) -> String {
    format!("{}, {}, {}", color >> 16 & 0xff, color >> 8 & 0xff, color & 0xff)
}

fn user(id: &str, with: &Drawing) -> Node {
    let options = &with.options;
    let user = id.parse::<Id>().ok();
    let own_guild = options.channel_id.and_then(|channel| lookup().channel(channel)).and_then(|channel| channel.guild_id);
    let guild = own_guild.or(options.guild_id);
    let name = user.and_then(|user| lookup().user_name(user, guild, options.channel_id));
    let (Some(user), Some(name)) = (user, name) else {
        return still("messaging.markdown.renderers.mention-renderer.span", label(None, format!("@{id}")));
    };
    let content = label(None, format!("@{name}"));
    if options.disable_interactions {
        return still("messaging.markdown.renderers.mention-renderer.span--2", content);
    }
    let child = jsx! {
        <FocusRing offset={-2.0} data-flx="messaging.markdown.renderers.mention-renderer.focus-ring">
            <span
                role="button"
                tabIndex={0}
                className={cx![styles::mention, styles::interactive]}
                onClick={|e: MouseEvent| e.stop_propagation()}
                onKeyDown={|e: KeyboardEvent| if is_keyboard_activation_key(&e.key()) {
                    e.prevent_default();
                    e.stop_propagation();
                }}
                data-flx="messaging.markdown.renderers.mention-renderer.button.stop-propagation"
            >
                {content}
            </span>
        </FocusRing>
    };
    if !slots::USER_POPOUT.is_filled() {
        return child;
    }
    slots::USER_POPOUT.call(UserPopout::new(user, guild, child))
}

fn role(id: &str, with: &Drawing) -> Node {
    let options = &with.options;
    let own_guild = options.channel_id.and_then(|channel| lookup().channel(channel)).and_then(|channel| channel.guild_id);
    let guild = own_guild.or(options.guild_id).or_else(|| lookup().selected_guild());
    let role = guild.zip(id.parse().ok()).and_then(|(guild, role)| lookup().role(guild, role));
    let Some(role) = role else {
        let content = label(None, jsx! { <>"@" {tr!("Unknown role")}</> });
        return still("messaging.markdown.renderers.mention-renderer.span--3", content);
    };
    let style = (role.color != 0).then(|| {
        let color = channels(role.color);
        style! {
            "--mention-color" => format!("rgb({color})"),
            "background-color" => format!("rgba({color}, 0.1)"),
            "box-shadow" => format!("inset 0 0 0 1px rgba({color}, 0.3)"),
        }
    });
    jsx! {
        <span className={styles::mention} style={style} data-flx="messaging.markdown.renderers.mention-renderer.span--4">
            {label(None, jsx! { <>"@" {role.name}</> })}
        </span>
    }
}

fn channel(id: &str, with: &Drawing) -> Node {
    let id = id.parse::<Id>().ok();
    let icon = |channel, kind, flx| Some(channel_icon(channel, kind, MentionRenderer::channelIcon, flx));
    let unknown = || {
        let icon =
            icon(None, channel_types::GUILD_TEXT, "messaging.markdown.renderers.mention-renderer.channel-icon");
        still("messaging.markdown.renderers.mention-renderer.span--5", label(icon, tr!("unknown-channel")))
    };
    let Some(channel) = id.and_then(|id| lookup().channel(id)) else {
        let Some(sent) = with.options.mention_channels.iter().find(|sent| Some(sent.id) == id) else { return unknown() };
        let icon =
            icon(Some(sent.id), sent.r#type, "messaging.markdown.renderers.mention-renderer.channel-icon--2");
        return still("messaging.markdown.renderers.mention-renderer.span--6", label(icon, &sent.name));
    };
    match channel.kind {
        channel_types::GUILD_CATEGORY => {
            return jsx! {
                <span data-flx="messaging.markdown.renderers.mention-renderer.span--7">"#" {channel.name}</span>
            };
        }
        channel_types::GUILD_TEXT
        | channel_types::GUILD_ANNOUNCEMENT
        | channel_types::GUILD_VOICE
        | channel_types::GUILD_STAGE_VOICE
        | channel_types::GUILD_LINK => {}
        _ if lookup().mentions_thread(&channel) => {}
        _ => return unknown(),
    }
    if with.options.disable_interactions {
        let icon =
            icon(Some(channel.id), channel.kind, "messaging.markdown.renderers.mention-renderer.channel-icon--3");
        return still("messaging.markdown.renderers.mention-renderer.span--8", label(icon, channel.name));
    }
    jsx! { <InteractiveChannelMention channel={channel} /> }
}

#[component]
pub(super) fn Mention(kind: MentionKind, drawing: Rc<Drawing>) -> Node {
    match &kind {
        MentionKind::User { id } => user(id, &drawing),
        MentionKind::Role { id } => role(id, &drawing),
        MentionKind::Channel { id } => channel(id, &drawing),
        MentionKind::Everyone => {
            still("messaging.markdown.renderers.mention-renderer.span--9", label(None, "@everyone"))
        }
        MentionKind::Here => still("messaging.markdown.renderers.mention-renderer.span--10", label(None, "@here")),
        MentionKind::Command { .. } => {
            still("messaging.markdown.renderers.mention-renderer.span--11", label(None, command_name(&kind)))
        }
        MentionKind::GuildNavigation { .. } => {
            let options = &drawing.options;
            let channel = options.channel_id.and_then(|channel| lookup().channel(channel));
            let guild = channel.and_then(|channel| channel.guild_id).or(options.guild_id);
            roles_navigation(guild, !options.disable_interactions)
        }
    }
}
