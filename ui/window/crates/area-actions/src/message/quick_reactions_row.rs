// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/QuickReactionsRow.tsx, with
// messaging/components/ReactionImage.tsx and expressions/utils/ExpressionImageCache.ts

use css::QuickReactionsRow as styles;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::skin_tone_utils::get_emoji_display_data;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use ui::utils::image_cache_utils::{has_image, load_image};
use view::prelude::*;

const PRELOAD_BATCH_SIZE: usize = 12;
const PRELOAD_ERROR_RETRY_DELAY_MS: f64 = 5000.0;
const MAX_TRACKED_FAILURES: usize = 512;

#[component]
pub fn ReactionImage(#[rest] rest: Attrs) -> Node {
    jsx! { <img loading="eager" data-flx="messaging.reaction-image.img" {..rest} /> }
}

#[component]
pub fn QuickReactionEmoji(emoji: Rc<FlatEmoji>) -> Node {
    let src = use_reaction_menu_emoji_src(&emoji);
    jsx! {
        <ReactionImage src={src} alt={&emoji.name} aria-hidden={true} draggable={false} className={styles::emojiImg}
            data-flx="ui.action-menu.message-context-menu.quick-reaction-context-menu-item.quick-reaction-emoji" />
    }
}

fn get_reaction_menu_emoji_src(emoji: &FlatEmoji, animation_allowed: bool) -> Str {
    match emoji.id {
        Some(id) => build_custom_emoji_url(id, emoji.animated && animation_allowed, None),
        None => get_emoji_display_data(emoji).url.unwrap_or_default(),
    }
}

pub fn use_reaction_menu_emoji_src(emoji: &FlatEmoji) -> Str {
    let animation_allowed = use_should_animate(ShouldAnimateKind::Emoji, emoji.animated, false, false);
    get_reaction_menu_emoji_src(emoji, animation_allowed)
}

/// Loads the pictures before the submenu shows them.
pub fn use_reaction_menu_image_preload(emojis: &[Rc<FlatEmoji>]) {
    let animation_allowed = use_should_animate(ShouldAnimateKind::Emoji, true, false, false);
    let mut urls: Vec<Str> = Vec::new();
    for url in emojis.iter().map(|emoji| get_reaction_menu_emoji_src(emoji, animation_allowed)) {
        if !url.is_empty() && !urls.contains(&url) {
            urls.push(url);
        }
    }
    use_effect(urls.clone(), move || preload_next(urls));
}

thread_local! {
    /// When each picture failed last.
    static FAILED_AT: RefCell<HashMap<Str, f64>> = RefCell::default();
}

fn preload_next(urls: Vec<Str>) {
    if urls.is_empty() {
        return;
    }
    // The source waits for an idle moment; one after the drawing is as good.
    view::set_timeout(0, move || {
        let (now, later) = urls.split_at(urls.len().min(PRELOAD_BATCH_SIZE));
        now.iter().for_each(preload_image);
        preload_next(later.to_vec());
    });
}

fn preload_image(url: &Str) {
    let is_waiting = FAILED_AT.with_borrow(|all| all.get(url).is_some_and(|at| js_sys::Date::now() - at < PRELOAD_ERROR_RETRY_DELAY_MS));
    if is_waiting || has_image(url) {
        return;
    }
    let url = url.clone();
    let loaded = with!((url) move || FAILED_AT.with_borrow_mut(|all| {
        all.remove(&*url);
    }));
    let failed = with!((url) move || FAILED_AT.with_borrow_mut(|all| {
        if all.len() >= MAX_TRACKED_FAILURES {
            all.clear();
        }
        all.insert(url.clone(), js_sys::Date::now());
    }));
    drop(load_image(&url, loaded, failed));
}
