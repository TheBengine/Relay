// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/LinkRenderer.tsx,
// messaging/components/LinkDestinationTooltip.tsx and messaging/hooks/useOpenInBrowserOnMiddleClick.ts

use super::{jump_link, Drawing};
use crate::lookup::{lookup, AppLink};
use crate::external_url::open_external_url;
use base::tr;
use css::{LinkRenderer, Markup as styles};
use icons::WarningIcon;
use markdown_ast::web::{self as address, decode_non_ascii_for_display};
use state::slots::{self, InAppLink};
use std::rc::Rc;
use ui::FocusRing;
use ui_base::tooltip::{Tooltip, TooltipMaxWidth, TooltipPosition};
use view::prelude::*;

/// `isTrustedExternalUrl`
pub fn is_trusted(url: &str) -> bool {
    web_sys::Url::new(url).is_ok_and(|url| lookup().trusts(&url.hostname()))
}

fn destination(url: Str, untrusted: bool) -> Callback<(), Node> {
    Callback::new(move |()| {
        jsx! {
            <span className={LinkRenderer::destination} data-flx="messaging.markdown.renderers.link-renderer.span">
                {untrusted.then(|| jsx! {
                    <WarningIcon
                        size={16}
                        weight="fill"
                        className={LinkRenderer::destinationWarningIcon}
                        data-flx="messaging.markdown.renderers.link-renderer.warning-icon"
                    />
                })}
                <span data-flx="messaging.markdown.renderers.link-renderer.span--2">{&url}</span>
            </span>
        }
    })
}

#[component]
pub fn LinkDestinationTooltip(url: Str, untrusted: bool, children: Node) -> Node {
    jsx! {
        <Tooltip text={destination(url, untrusted)} position={TooltipPosition::Bottom} maxWidth={TooltipMaxWidth::Xl}>
            {children}
        </Tooltip>
    }
}

/// `text` is what stands for the address, already drawn.
#[component]
pub(super) fn Link(url: Str, text: Option<Node>, drawing: Rc<Drawing>) -> Node {
    let options = &drawing.options;
    let link = lookup().app_link(&url);
    let wanted = match &link {
        Some(AppLink::Jump { scope, channel, .. }) if scope != "@me" => {
            let known = channel.parse().ok().and_then(|channel| lookup().channel(channel)).is_some();
            (!known).then(|| (scope.clone(), channel.clone()))
        }
        _ => None,
    };
    use_effect(wanted.clone(), move || {
        if let Some((guild, channel)) = wanted {
            lookup().want_channel(&guild, &channel);
        }
    });
    if lookup().hides_link(&url) {
        return jsx! {
            <span className={styles::link} data-flx="messaging.markdown.renderers.link-renderer.invite-masked">
                {tr!("Invite link masked while sharing")}
            </span>
        };
    }
    let has_text = text.is_some();
    let back = (options.message_id, options.channel_id);
    if let Some(link) = link.filter(|_| !has_text) {
        let interactive = !drawing.is_inline() && !options.disable_interactions;
        let pill = jump_link::draw(link, back, url, interactive);
        return if interactive { jsx! { <FocusRing offset={-2.0}>{pill}</FocusRing> } } else { pill };
    }
    let content = text.unwrap_or_else(|| decode_non_ascii_for_display(&url).into_node());
    if options.disable_interactions {
        return jsx! {
            <span className={styles::link} data-flx="messaging.markdown.renderers.link-renderer.span">{content}</span>
        };
    }
    let open_in_app = (slots::IN_APP_LINK.is_filled())
        .then(|| slots::IN_APP_LINK.call(InAppLink { url: url.clone(), guild: options.guild_id, back }))
        .flatten();
    let is_internal = open_in_app.is_some();
    let is_untrusted = !is_internal && address::parse(&url).is_some() && !is_trusted(&url);
    let warm = with!((url) move || lookup().warm_url(&url));
    let click = with!((url) move |e: MouseEvent| {
        e.stop_propagation();
        e.prevent_default();
        match &open_in_app {
            Some(open) => open.run(),
            None if is_untrusted && slots::WARN_OF_LINK.is_filled() => slots::WARN_OF_LINK.call(url.clone()),
            None => open_external_url(&url),
        }
    });
    let middle_click = with!((url) move |e: MouseEvent| {
        if is_internal || e.button() != 1 {
            return;
        }
        e.prevent_default();
        e.stop_propagation();
        if !is_trusted(&url) && slots::WARN_OF_LINK.is_filled() {
            slots::WARN_OF_LINK.call(url.clone());
        } else {
            open_external_url(&url);
        }
    });
    let element = jsx! {
        <FocusRing offset={-2.0} data-flx="messaging.markdown.renderers.link-renderer.focus-ring--2">
            <a
                href={lookup().fresh_url(&url)}
                target={(!is_internal).then_some("_blank")}
                rel={(!is_internal).then_some("noopener noreferrer")}
                onPointerEnter={warm.clone()}
                onFocus={warm}
                onClick={click}
                onAuxClick={middle_click}
                className={styles::link}
                data-flx="messaging.markdown.renderers.link-renderer.a"
            >
                {content}
            </a>
        </FocusRing>
    };
    if !has_text {
        return element;
    }
    jsx! { <LinkDestinationTooltip url={url} untrusted={is_untrusted}>{element}</LinkDestinationTooltip> }
}
