// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/EmojiRenderer.tsx and
// messaging/utils/markdown/EmojiDetector.ts

use super::Drawing;
use crate::lookup::lookup;
use base::tr;
use base::unicode_emojis::unicode_emojis;
use markdown_ast::EmojiKind;
use state::slots::{self, EmojiMenu, EmojiPopout};
use std::rc::Rc;
use ui::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// Whether the pointer is on the message around this text; the message list provides it.
pub static MESSAGE_HOVERED: Context<bool> = Context::new(|| false);

const IMAGE_SIZE: u32 = 128;
const ENLARGED_IMAGE_SIZE: u32 = 240;
const TOOLTIP_DELAY: i32 = 500;

#[component]
pub(super) fn Emoji(kind: EmojiKind, drawing: Rc<Drawing>) -> Node {
    let options = &drawing.options;
    let is_plain = options.disable_interactions || options.disable_emoji_interactions;
    let failed_url = use_state(|| None::<Str>);
    let hovered = use_context(&MESSAGE_HOVERED);
    let known = match &kind {
        EmojiKind::Custom { id, .. } => id.parse().ok().and_then(|id| lookup().emoji(id)),
        EmojiKind::Standard { .. } => None,
    };
    let (name, label, is_animated, copy_text): (Str, Str, bool, Str) = match &kind {
        EmojiKind::Standard { raw, name, .. } => {
            let name: Str = format!(":{name}:").into();
            let label = unicode_emojis().display_name(raw).map_or_else(|| name.clone(), Str::from);
            (name, label, false, raw.into())
        }
        EmojiKind::Custom { id, name, animated } => {
            let shown = known.as_ref().map(|emoji| &*emoji.name).filter(|name| !name.is_empty()).unwrap_or(name);
            let shown: Str = format!(":{shown}:").into();
            let copy = format!("<{}:{name}:{id}>", if *animated { "a" } else { "" });
            (shown.clone(), shown, known.as_ref().map_or(*animated, |emoji| emoji.animated), copy.into())
        }
    };
    let is_animatable = is_animated && !options.disable_animated_emoji;
    let animated = is_animatable && lookup().animates_emojis(hovered);
    let url_of = |jumbo: bool| match &kind {
        EmojiKind::Standard { codepoints, .. } => lookup().unicode_emoji_url(codepoints),
        EmojiKind::Custom { id, .. } => {
            lookup().custom_emoji_url(id, animated, if jumbo { ENLARGED_IMAGE_SIZE } else { IMAGE_SIZE })
        }
    };
    let url = url_of(drawing.jumbo_emojis);
    let class = cx!["emoji", (drawing.jumbo_emojis, "jumboable")];
    let has_failed = url.is_some() && failed_url.get() == url;
    let accessible_name =
        if has_failed { tr!("{emojiName} (failed to load)", emojiName = &*label) } else { label.clone() };
    let custom_id = match &kind {
        EmojiKind::Custom { id, .. } if !id.is_empty() => Some(Str::from(id)),
        _ => None,
    };
    let guild = known.as_ref().and_then(|emoji| emoji.guild_id);

    let (channel, message) = (options.channel_id, options.message_id);
    let menu = with!((custom_id, kind) move |e: MouseEvent| {
        let (Some(emoji), EmojiKind::Custom { name, .. }) = (&custom_id, &kind) else { return };
        e.prevent_default();
        e.stop_propagation();
        slots::EMOJI_MENU.call(EmojiMenu {
            emoji: emoji.clone(),
            name: known.as_ref().map_or_else(|| name.into(), |emoji| emoji.name.clone()),
            animated: is_animated,
            guild,
            channel,
            message,
            event: e.clone(),
            extra: None,
        });
    });
    let identity = Attrs::new()
        .set("data-message-id", options.message_id.map(|id| id.to_string()))
        .set("data-message-emoji", "true")
        .set("data-emoji-id", custom_id.clone())
        .set("data-animated", is_animated)
        .on("contextmenu", menu);
    let element = |flx: &'static str| match &url {
        Some(url) => jsx! {
            <img
                draggable={false}
                className={class.clone()}
                alt={copy_text.clone()}
                aria-label={accessible_name.clone()}
                src={url.clone()}
                style={style! { "opacity" => has_failed.then_some("0.5") }}
                {..identity.clone()}
                onError={move |e: AnyEvent| failed_url.set(e.target_element().and_then(|img| img.get_attribute("src")).map(Str::from))}
                loading="eager"
                data-flx={flx}
            />
        },
        None => {
            let (class, text) = match &kind {
                EmojiKind::Standard { raw, .. } => (Some(class.clone()), Str::from(raw)),
                EmojiKind::Custom { .. } => (None, name.clone()),
            };
            jsx! {
                <span className={class} role="img" aria-label={accessible_name.clone()} {..identity.clone()} data-flx={flx}>
                    {text}
                </span>
            }
        }
    };
    if is_plain {
        return element("messaging.markdown.renderers.emoji-renderer.emoji.plain");
    }
    if options.disable_emoji_info_card {
        let text = Callback::new(move |()| label.clone().into_node());
        return jsx! {
            <Tooltip text={text} delay={TOOLTIP_DELAY}>
                {element("messaging.markdown.renderers.emoji-renderer.emoji.plain")}
            </Tooltip>
        };
    }
    let child = jsx! {
        <span
            role="button"
            tabIndex={0}
            aria-label={accessible_name.clone()}
            data-emoji-interactive="true"
            data-flx="messaging.markdown.renderers.emoji-renderer.button.open-info-card"
        >
            {element("messaging.markdown.renderers.emoji-renderer.emoji.context-menu")}
        </span>
    };
    if !slots::EMOJI_POPOUT.is_filled() {
        return jsx! { <FocusRing offset={-2.0}>{child}</FocusRing> };
    }
    slots::EMOJI_POPOUT.call(EmojiPopout { emoji: custom_id, guild, name, label, preview_url: url_of(false), child })
}
