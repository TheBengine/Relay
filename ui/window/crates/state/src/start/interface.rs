// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::slots::{KEEP_UNDER_REDUCED_MOTION, LOAD_SCRIPT_FONT, SERVER_THEME};
use crate::user::user_settings::AnimatedMediaKind;
use crate::user::user_settings_commands::update;
use crate::user_settings;
use base::wire::{Field, UserSettings};
use base::Str;
use ui::accessibility::{accessibility, connect_user_settings, AnimatedMedia, AnimatedMediaPatch, StickerAnimation, UserSettingsLink};
use ui::theme::{account_theme, load_script_faces, save_synced_theme_with, ThemeType};
use view::Callback;

fn save(settings: UserSettings) {
    // A refusal is reported and undone by the store itself.
    view::spawn(async move { drop(update(settings).await) });
}

fn field<T>(value: Option<T>) -> Field<T> {
    value.map_or(Field::Absent, Field::Is)
}

/// The settings that `ui-base` shows and the account keeps: theme, pictures that move, fonts.
pub fn start() {
    LOAD_SCRIPT_FONT.fill(load_script_faces);
    SERVER_THEME.fill(|theme: Str| account_theme().update_server_theme(Some(&theme)));
    save_synced_theme_with(|theme: ThemeType| save(UserSettings { theme: Field::Is(theme.as_str().into()), ..Default::default() }));
    KEEP_UNDER_REDUCED_MOTION.fill(|kind| match kind {
        AnimatedMediaKind::Emoji => accessibility().keep_animated_emoji_under_reduced_motion(),
        AnimatedMediaKind::Gif => accessibility().keep_gif_auto_play_under_reduced_motion(),
        AnimatedMediaKind::Sticker => accessibility().keep_sticker_animation_under_reduced_motion(),
    });
    connect_user_settings(UserSettingsLink {
        animated_media: Callback::new(|()| AnimatedMedia {
            animate_emoji: user_settings().animate_emoji(),
            gif_auto_play: user_settings().gif_auto_play(),
            animate_stickers: StickerAnimation::from_number(user_settings().animate_stickers().into()).unwrap_or_default(),
        }),
        update: Callback::new(|patch: AnimatedMediaPatch| {
            save(UserSettings {
                animate_emoji: field(patch.animate_emoji),
                gif_auto_play: field(patch.gif_auto_play),
                animate_stickers: field(patch.animate_stickers.map(|stickers| stickers as u32)),
                ..Default::default()
            })
        }),
    });
}
