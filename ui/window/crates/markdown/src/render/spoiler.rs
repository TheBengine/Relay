// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/common/FormattingElements.tsx and
// messaging/utils/SpoilerUtils.ts

use super::{draw_all, Drawing};
use crate::lookup::lookup;
use ui_base::utils::keyboard_utils::is_keyboard_activation_key;
use crate::text::normalise_url_for_comparison;
use base::constants::user_constants::render_spoilers;
use base::{tr, Id};
use css::Markup as styles;
use markdown_ast::Node as Ast;
use std::collections::HashSet;
use std::rc::Rc;
use ui::FocusRing;
use view::prelude::*;

/// What has been uncovered in one message, so a link and its preview open together.
#[derive(Clone, PartialEq)]
struct SpoilerSync(State<Rc<HashSet<Str>>>);
static SPOILER_SYNC: Context<Option<SpoilerSync>> = Context::new(|| None);

#[component]
pub fn SpoilerSyncProvider(children: Node) -> Node {
    let revealed = use_state(Rc::<HashSet<Str>>::default);
    SPOILER_SYNC.provide(Some(SpoilerSync(revealed)), children)
}

pub fn spoilers_auto_reveal(setting: u32, channel: Option<Id>) -> bool {
    match setting {
        render_spoilers::ALWAYS => true,
        render_spoilers::IF_MODERATOR => channel.is_some_and(|channel| lookup().can_manage_messages(channel)),
        _ => false,
    }
}

pub struct SpoilerState {
    pub hidden: bool,
    pub auto_revealed: bool,
    pub reveal: Callback,
}

pub fn use_spoiler_state(is_spoiler: bool, channel: Option<Id>, sync_keys: Rc<Vec<Str>>) -> SpoilerState {
    let manually = use_state(|| false);
    let sync = use_context(&SPOILER_SYNC);
    let auto_reveal = !is_spoiler || spoilers_auto_reveal(lookup().settings().render_spoilers, channel);
    let shared = sync.as_ref().is_some_and(|sync| sync.0.with(|known| sync_keys.iter().any(|key| known.contains(key))));
    let reveal = Callback::new(move |()| {
        manually.set(true);
        let Some(SpoilerSync(revealed)) = sync.as_ref().filter(|_| !sync_keys.is_empty()) else { return };
        let mut known = (*revealed.get()).clone();
        known.extend(sync_keys.iter().cloned());
        revealed.set(Rc::new(known));
    });
    SpoilerState {
        hidden: is_spoiler && !auto_reveal && !manually.get() && !shared,
        auto_revealed: auto_reveal || shared,
        reveal,
    }
}

fn collect_urls(nodes: &[Ast], urls: &mut Vec<Str>) {
    for node in nodes {
        match node {
            Ast::Link { url, .. } => {
                if let Some(url) = normalise_url_for_comparison(url).map(Str::from).filter(|url| !urls.contains(url)) {
                    urls.push(url);
                }
            }
            Ast::Sequence { children }
            | Ast::Strong { children, .. }
            | Ast::Emphasis { children, .. }
            | Ast::Underline { children, .. }
            | Ast::Strikethrough { children, .. }
            | Ast::Spoiler { children, .. }
            | Ast::Blockquote { children, .. }
            | Ast::Heading { children, .. }
            | Ast::Subtext { children }
            | Ast::Alert { children, .. } => collect_urls(children, urls),
            _ => {}
        }
    }
}

#[component]
pub(super) fn Spoiler(nodes: Rc<Vec<Ast>>, is_block: bool, drawing: Rc<Drawing>) -> Node {
    let mut urls = Vec::new();
    collect_urls(&nodes, &mut urls);
    let state = use_spoiler_state(true, drawing.options.channel_id, Rc::new(urls));
    let revealed = !state.hidden || state.auto_revealed;
    let trigger = if revealed {
        Attrs::new()
    } else {
        let (click, key) = (state.reveal.clone(), state.reveal);
        Attrs::new()
            .on("click", move || click.run())
            .on("keydown", move |e: KeyboardEvent| {
                if is_keyboard_activation_key(&e.key()) {
                    e.prevent_default();
                    key.run();
                }
            })
            .set("role", "button")
            .set("aria-label", tr!("Click to reveal spoiler"))
    };
    let content = if revealed { draw_all(&nodes, &drawing) } else { draw_all(&nodes, &drawing.with_still_emojis()) };
    let (wrapper, spoiler) = if is_block {
        (styles::blockSpoilerWrapper, styles::blockSpoiler)
    } else {
        (styles::spoilerWrapper, styles::spoiler)
    };
    jsx! {
        <span className={wrapper} data-flx="messaging.markdown.renderers.common.formatting-elements.spoiler-renderer.span">
            <FocusRing offset={-2.0} data-flx="messaging.markdown.renderers.common.formatting-elements.spoiler-renderer.focus-ring">
                <span
                    className={spoiler}
                    data-revealed={revealed}
                    tabIndex={if revealed { -1 } else { 0 }}
                    {..trigger}
                    data-flx="messaging.markdown.renderers.common.formatting-elements.spoiler-renderer.button.click"
                >
                    <span
                        className={styles::spoilerContent}
                        aria-hidden={!revealed}
                        data-flx="messaging.markdown.renderers.common.formatting-elements.spoiler-renderer.span--3"
                    >
                        {content}
                    </span>
                </span>
            </FocusRing>
        </span>
    }
}
