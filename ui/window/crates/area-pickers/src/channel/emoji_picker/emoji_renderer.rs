// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/emoji_picker/EmojiRenderer.tsx

use super::emoji_picker_constants::get_sprite_style;
use crate::menus::emoji_context_menu_items::EmojiContextMenuItems;
use css::EmojiPicker as styles;
use state::emoji::emoji_picker::get_emoji_usage_key;
use state::emoji::emoji_types::FlatEmoji;
use state::emoji_picker;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::expression_permission_utils::AvailabilityCheck;
use std::rc::Rc;
use ui::commands::context_menu_commands::open_from_event;
use ui::utils::image_cache_utils::load_image;
use ui_base::focus_ring::{FocusRing, Offset};
use view::prelude::*;

const PICKER_IMAGE_RETRY_LIMIT: u32 = 3;

/// A picture that is tried again when it does not come, and hidden until it is there.
#[component]
fn PickerEmojiImage(src: Str, alt: Str, #[rest] rest: Attrs) -> Node {
    let image = use_ref(|| None::<HtmlElement>);
    let has_loaded = use_ref(|| false);
    let retries = use_ref(|| 0u32);
    let retry = use_ref(|| None::<Cleanup>);
    use_effect(src.clone(), move || {
        retries.set(0);
        Cleanup::new(move || retry.set(None))
    });
    let handle_error = with!((src) move || {
        if has_loaded.get() || retries.get() >= PICKER_IMAGE_RETRY_LIMIT {
            return;
        }
        retries.set(retries.get() + 1);
        retry.set(None);
        let again = with!((src) move || {
            if let Some(image) = image.get().filter(|image| image.get_attribute("src").as_deref() == Some(&src)) {
                let _ = image.set_attribute("src", &src);
            }
        });
        let call_off = load_image(&src, again, || ());
        retry.set(Some(Cleanup::new(move || call_off())));
    });
    let handle_load = move || {
        if has_loaded.get() {
            return;
        }
        std::mem::forget(Frame::next(move |_| {
            if let Some(image) = image.get() {
                has_loaded.set(true);
                let _ = image.class_list().remove_1(styles::emojiImageLoading);
            }
        }));
    };
    jsx! {
        <img {..rest} ref={image} src={src} alt={alt}
            className={cx![styles::emojiImage, (!has_loaded.get(), styles::emojiImageLoading)]}
            onLoad={handle_load} onError={handle_error} />
    }
}

#[component]
pub fn EmojiRenderer(
    emoji: Rc<FlatEmoji>,
    handle_hover: Callback<Option<Rc<FlatEmoji>>>,
    /// With whether Shift is held.
    handle_select: Callback<(Rc<FlatEmoji>, bool)>,
    skin_tone: Str,
    get_availability: Callback<Rc<FlatEmoji>, AvailabilityCheck>,
    should_animate: bool,
    is_highlighted: bool,
    should_scroll_into_view: bool,
    #[rest] rest: Attrs,
) -> Node {
    let button = use_ref(|| None::<HtmlElement>);
    use_effect(should_scroll_into_view, move || {
        if let Some(button) = button.get().filter(|_| should_scroll_into_view) {
            let options = web::ScrollIntoViewOptions::new();
            options.set_block(web::ScrollLogicalPosition::Nearest);
            options.set_inline(web::ScrollLogicalPosition::Nearest);
            button.scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
    let can_use = get_availability.call(emoji.clone()).can_use;
    let handle_click = with!((emoji) move |event: MouseEvent| {
        if !can_use || event.alt_key() {
            event.prevent_default();
            event.stop_propagation();
            if can_use {
                emoji_picker().toggle_favorite(&get_emoji_usage_key(&emoji));
            }
            return;
        }
        handle_select.call((emoji.clone(), event.shift_key()));
    });
    let handle_context_menu = with!((emoji) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let menu = with!((emoji) move |on_close: Callback| jsx! {
            <EmojiContextMenuItems emoji={emoji.clone()} onClose={on_close} />
        });
        open_from_event(&event, menu, Default::default());
    });
    let sprite = if emoji.id.is_none() { get_sprite_style(&emoji, &skin_tone) } else { None };
    let picture = match (sprite, emoji.id) {
        (Some(sprite), _) => jsx! {
            <div className={styles::spriteEmoji} style={sprite} data-flx="channel.emoji-picker.emoji-renderer.sprite-emoji" />
        },
        (_, Some(id)) => jsx! {
            <PickerEmojiImage src={build_custom_emoji_url(id, should_animate && emoji.animated, None)}
                alt={emoji.name.clone()} data-flx="channel.emoji-picker.emoji-renderer.emoji-image" />
        },
        _ => jsx! {
            <PickerEmojiImage src={emoji.url().unwrap_or_default()} alt={emoji.name.clone()}
                data-flx="channel.emoji-picker.emoji-renderer.emoji-image--3" />
        },
    };
    let label = emoji.unicode.as_ref().map_or(emoji.name.clone(), |unicode| unicode.display_name.to_string().into());
    jsx! {
        <FocusRing offset={Offset::all(-2.0)}>
            <button type="button" tabIndex={-1} ref={button}
                onMouseEnter={with!((emoji, handle_hover) move || handle_hover.call(Some(emoji.clone())))}
                onMouseLeave={move || handle_hover.call(None)} onClick={handle_click} onContextMenu={handle_context_menu}
                className={cx![
                    styles::emojiRenderer,
                    (is_highlighted, styles::selectedEmojiRenderer),
                    (!can_use, "cursor-not-allowed"),
                ]}
                aria-label={label} aria-disabled={if can_use { "false" } else { "true" }}
                aria-selected={if is_highlighted { "true" } else { "false" }} role="gridcell" {..rest}>
                {picture}
            </button>
        </FocusRing>
    }
}
