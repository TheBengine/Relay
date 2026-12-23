// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/emoji_picker/EmojiPickerInspector.tsx

use super::emoji_picker_constants::get_sprite_style;
use css::EmojiPicker as styles;
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::{emoji, guilds};
use std::rc::Rc;
use ui::i18n::Trans;
use view::prelude::*;

/// Below the emojis: the one under the pointer, larger and with its names.
#[component]
pub fn EmojiPickerInspector(hovered_emoji: Option<Rc<FlatEmoji>>) -> Node {
    let skin_tone = emoji().skin_tone();
    let is_animated = hovered_emoji.as_ref().is_some_and(|emoji| emoji.animated);
    let should_animate = use_should_animate(ShouldAnimateKind::Emoji, is_animated, hovered_emoji.is_some(), false);
    let shown = hovered_emoji.map(|emoji| {
        let sprite = if emoji.id.is_none() { get_sprite_style(&emoji, &skin_tone) } else { None };
        let display_name = emoji.unicode.as_ref().map(|unicode| Str::from(unicode.display_name.to_string()));
        let display_name = display_name.filter(|name| !name.is_empty());
        let names = Str::from(emoji.all_names_string());
        let source_guild = emoji.guild_id.and_then(|id| guilds().get_guild(id));
        let picture = match sprite {
            Some(sprite) => jsx! {
                <div className={styles::inspectorEmojiSprite} style={sprite}
                    data-flx="channel.emoji-picker.emoji-picker-inspector.render-emoji.inspector-emoji-sprite" />
            },
            None => {
                let url = match emoji.id {
                    Some(id) => Some(build_custom_emoji_url(id, should_animate && emoji.animated, None)),
                    None => emoji.url(),
                };
                jsx! {
                    <img src={url.unwrap_or_default()} alt={display_name.clone().unwrap_or(emoji.name.clone())}
                        className={styles::inspectorEmoji}
                        data-flx="channel.emoji-picker.emoji-picker-inspector.render-emoji.inspector-emoji" />
                }
            }
        };
        jsx! {
            <>
                {picture}
                <div className={styles::inspectorTextContainer}
                    data-flx="channel.emoji-picker.emoji-picker-inspector.inspector-text-container">
                    <span className={styles::inspectorText} data-flx="channel.emoji-picker.emoji-picker-inspector.inspector-text">
                        {display_name.clone().unwrap_or(names.clone())}
                    </span>
                    {display_name.is_some().then(|| jsx! {
                        <span className={styles::inspectorSourceText}
                            data-flx="channel.emoji-picker.emoji-picker-inspector.inspector-shortcodes">{names}</span>
                    })}
                    {source_guild.map(|guild| jsx! {
                        <span className={styles::inspectorSourceText}
                            data-flx="channel.emoji-picker.emoji-picker-inspector.inspector-source-text">
                            <Trans>"from "</Trans>
                            <strong data-flx="channel.emoji-picker.emoji-picker-inspector.strong"><Trans>{guild.name.clone()}</Trans></strong>
                        </span>
                    })}
                </div>
            </>
        }
    });
    jsx! { <div className={styles::inspector} data-flx="channel.emoji-picker.emoji-picker-inspector.inspector">{shown}</div> }
}
