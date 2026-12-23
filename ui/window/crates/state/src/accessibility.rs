// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/Accessibility.ts: the settings that follow the account.
// The store itself is `ui_base::accessibility`, which also says what stays on this computer (zoom, motion, the cat).

use host::synced::preferences::{self as proto, AccessibilitySettings};
use host::synced::{field, synced_field};
use ui_base::accessibility::{
    accessibility, Accessibility, AccessibilityPatch, AccessibilitySettings as Settings, ChannelTypingIndicatorMode, DmMessagePreviewMode,
    HdrDisplayMode, StickerAnimation,
};

fn to_message(now: Settings) -> AccessibilitySettings {
    AccessibilitySettings {
        always_underline_links: now.always_underline_links,
        hide_keyboard_hints: now.hide_keyboard_hints,
        mobile_sticker_animation_overridden: now.mobile_sticker_animation_overridden,
        mobile_gif_autoplay_overridden: now.mobile_gif_auto_play_overridden,
        mobile_animate_emoji_overridden: now.mobile_animate_emoji_overridden,
        auto_send_klipy_gifs: now.auto_send_klipy_gifs,
        saturation_factor: Some(now.saturation_factor),
        dim_strikethrough_text: Some(now.dim_strikethrough_text),
        enable_text_selection: Some(now.enable_text_selection),
        show_message_send_button: Some(now.show_message_send_button),
        show_textarea_focus_ring: Some(now.show_textarea_focus_ring),
        message_group_spacing: Some(now.message_group_spacing),
        compact_message_group_spacing: Some(now.compact_message_group_spacing),
        message_gutter: Some(now.message_gutter),
        font_size: Some(now.font_size),
        show_user_avatars_in_compact_mode: Some(now.show_user_avatars_in_compact_mode),
        mobile_gif_autoplay_value: Some(now.mobile_gif_auto_play_value),
        mobile_animate_emoji_value: Some(now.mobile_animate_emoji_value),
        show_gif_button: Some(now.show_gif_button),
        show_memes_button: Some(now.show_memes_button),
        show_stickers_button: Some(now.show_stickers_button),
        show_emoji_button: Some(now.show_emoji_button),
        show_media_favorite_button: Some(now.show_media_favorite_button),
        show_media_download_button: Some(now.show_media_download_button),
        show_media_delete_button: Some(now.show_media_delete_button),
        show_suppress_embeds_button: Some(now.show_suppress_embeds_button),
        show_gif_indicator: Some(now.show_gif_indicator),
        animate_gif_picker: Some(now.animate_gif_picker),
        show_attachment_expiry_indicator: Some(now.show_attachment_expiry_indicator),
        show_message_action_bar: Some(now.show_message_action_bar),
        show_message_action_bar_quick_reactions: Some(now.show_message_action_bar_quick_reactions),
        show_message_action_bar_shift_expand: Some(now.show_message_action_bar_shift_expand),
        show_message_action_bar_only_more_button: Some(now.show_message_action_bar_only_more_button),
        show_default_emojis_in_autocomplete: Some(now.show_default_emojis_in_expression_autocomplete),
        show_custom_emojis_in_autocomplete: Some(now.show_custom_emojis_in_expression_autocomplete),
        show_stickers_in_autocomplete: Some(now.show_stickers_in_expression_autocomplete),
        show_memes_in_autocomplete: Some(now.show_memes_in_expression_autocomplete),
        voice_channel_join_requires_double_click: Some(now.voice_channel_join_requires_double_click),
        show_favorites: Some(now.show_favorites),
        enable_tts_command: Some(now.enable_tts_command),
        tts_rate: Some(now.tts_rate),
        screen_reader_announce_new_messages: Some(now.screen_reader_announce_new_messages),
        show_faded_unread_on_muted_channels: Some(now.show_faded_unread_on_muted_channels),
        show_context_menu_shortcuts: Some(now.show_context_menu_shortcuts),
        confirm_before_starting_calls: Some(now.confirm_before_starting_calls),
        confirm_before_joining_voice_channels: Some(now.confirm_before_joining_voice_channels),
        preserve_edit_draft: Some(now.preserve_edit_draft),
        stay_interactive_when_unfocused: Some(now.stay_interactive_when_unfocused),
        scroll_to_bottom_on_message_send: Some(now.scroll_to_bottom_on_message_send),
        message_double_click_actions: Some(now.message_double_click_actions),
        sequential_file_send: Some(now.sequential_file_send),
        mobile_sticker_animation_value: Some(now.mobile_sticker_animation_value as i32),
        custom_theme_css: now.custom_theme_css,
        channel_typing_indicator_mode: match now.channel_typing_indicator_mode {
            ChannelTypingIndicatorMode::Avatars => proto::ChannelTypingIndicatorMode::AVATARS,
            ChannelTypingIndicatorMode::IndicatorOnly => proto::ChannelTypingIndicatorMode::INDICATOR_ONLY,
            ChannelTypingIndicatorMode::Hidden => proto::ChannelTypingIndicatorMode::HIDDEN,
        },
        dm_message_preview_mode: match now.dm_message_preview_mode {
            DmMessagePreviewMode::All => proto::DmMessagePreviewMode::ALL,
            DmMessagePreviewMode::UnreadOnly => proto::DmMessagePreviewMode::UNREAD_ONLY,
            DmMessagePreviewMode::None => proto::DmMessagePreviewMode::NONE,
        },
        hdr_display_mode: match now.hdr_display_mode {
            HdrDisplayMode::Full => proto::HdrDisplayMode::FULL,
            HdrDisplayMode::Standard => proto::HdrDisplayMode::STANDARD,
        },
        ..Default::default()
    }
}

fn to_patch(message: &AccessibilitySettings) -> AccessibilityPatch {
    AccessibilityPatch {
        always_underline_links: Some(message.always_underline_links),
        hide_keyboard_hints: Some(message.hide_keyboard_hints),
        mobile_sticker_animation_overridden: Some(message.mobile_sticker_animation_overridden),
        mobile_gif_auto_play_overridden: Some(message.mobile_gif_autoplay_overridden),
        mobile_animate_emoji_overridden: Some(message.mobile_animate_emoji_overridden),
        auto_send_klipy_gifs: Some(message.auto_send_klipy_gifs),
        saturation_factor: message.saturation_factor,
        dim_strikethrough_text: message.dim_strikethrough_text,
        enable_text_selection: message.enable_text_selection,
        show_message_send_button: message.show_message_send_button,
        show_textarea_focus_ring: message.show_textarea_focus_ring,
        message_group_spacing: message.message_group_spacing,
        compact_message_group_spacing: message.compact_message_group_spacing,
        message_gutter: message.message_gutter,
        font_size: message.font_size,
        show_user_avatars_in_compact_mode: message.show_user_avatars_in_compact_mode,
        mobile_gif_auto_play_value: message.mobile_gif_autoplay_value,
        mobile_animate_emoji_value: message.mobile_animate_emoji_value,
        show_gif_button: message.show_gif_button,
        show_memes_button: message.show_memes_button,
        show_stickers_button: message.show_stickers_button,
        show_emoji_button: message.show_emoji_button,
        show_media_favorite_button: message.show_media_favorite_button,
        show_media_download_button: message.show_media_download_button,
        show_media_delete_button: message.show_media_delete_button,
        show_suppress_embeds_button: message.show_suppress_embeds_button,
        show_gif_indicator: message.show_gif_indicator,
        animate_gif_picker: message.animate_gif_picker,
        show_attachment_expiry_indicator: message.show_attachment_expiry_indicator,
        show_message_action_bar: message.show_message_action_bar,
        show_message_action_bar_quick_reactions: message.show_message_action_bar_quick_reactions,
        show_message_action_bar_shift_expand: message.show_message_action_bar_shift_expand,
        show_message_action_bar_only_more_button: message.show_message_action_bar_only_more_button,
        show_default_emojis_in_expression_autocomplete: message.show_default_emojis_in_autocomplete,
        show_custom_emojis_in_expression_autocomplete: message.show_custom_emojis_in_autocomplete,
        show_stickers_in_expression_autocomplete: message.show_stickers_in_autocomplete,
        show_memes_in_expression_autocomplete: message.show_memes_in_autocomplete,
        voice_channel_join_requires_double_click: message.voice_channel_join_requires_double_click,
        show_favorites: message.show_favorites,
        enable_tts_command: message.enable_tts_command,
        tts_rate: message.tts_rate,
        screen_reader_announce_new_messages: message.screen_reader_announce_new_messages,
        show_faded_unread_on_muted_channels: message.show_faded_unread_on_muted_channels,
        show_context_menu_shortcuts: message.show_context_menu_shortcuts,
        confirm_before_starting_calls: message.confirm_before_starting_calls,
        confirm_before_joining_voice_channels: message.confirm_before_joining_voice_channels,
        preserve_edit_draft: message.preserve_edit_draft,
        stay_interactive_when_unfocused: message.stay_interactive_when_unfocused,
        scroll_to_bottom_on_message_send: message.scroll_to_bottom_on_message_send,
        message_double_click_actions: message.message_double_click_actions,
        sequential_file_send: message.sequential_file_send,
        mobile_sticker_animation_value: message.mobile_sticker_animation_value.and_then(|value| StickerAnimation::from_number(value.into())),
        custom_theme_css: message.custom_theme_css.clone().map(Some),
        channel_typing_indicator_mode: Some(match message.channel_typing_indicator_mode {
            proto::ChannelTypingIndicatorMode::INDICATOR_ONLY => ChannelTypingIndicatorMode::IndicatorOnly,
            proto::ChannelTypingIndicatorMode::HIDDEN => ChannelTypingIndicatorMode::Hidden,
            _ => ChannelTypingIndicatorMode::Avatars,
        }),
        dm_message_preview_mode: Some(match message.dm_message_preview_mode {
            proto::DmMessagePreviewMode::UNREAD_ONLY => DmMessagePreviewMode::UnreadOnly,
            proto::DmMessagePreviewMode::NONE => DmMessagePreviewMode::None,
            _ => DmMessagePreviewMode::All,
        }),
        hdr_display_mode: Some(match message.hdr_display_mode {
            proto::HdrDisplayMode::STANDARD => HdrDisplayMode::Standard,
            _ => HdrDisplayMode::Full,
        }),
        ..Default::default()
    }
}

pub fn start() {
    let apply = |store: &Accessibility, message: &AccessibilitySettings| store.apply_synced(to_patch(message));
    synced_field(field::ACCESSIBILITY, accessibility(), |store| to_message(store.synced_snapshot()), apply).start();
    accessibility().apply_stored_zoom();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every setting that follows the account comes back as it was sent.
    #[test]
    fn what_is_sent_is_what_is_read() {
        let sent = AccessibilitySettings {
            always_underline_links: true,
            show_favorites: Some(false),
            tts_rate: Some(1.5),
            custom_theme_css: Some("a {}".into()),
            mobile_sticker_animation_value: Some(2),
            channel_typing_indicator_mode: proto::ChannelTypingIndicatorMode::HIDDEN,
            dm_message_preview_mode: proto::DmMessagePreviewMode::UNREAD_ONLY,
            hdr_display_mode: proto::HdrDisplayMode::STANDARD,
            ..to_message(Settings::default())
        };
        let patch = to_patch(&sent);
        assert_eq!((patch.show_favorites, patch.tts_rate, patch.always_underline_links), (Some(false), Some(1.5), Some(true)));
        let read = Settings {
            always_underline_links: patch.always_underline_links.unwrap(),
            show_favorites: patch.show_favorites.unwrap(),
            tts_rate: patch.tts_rate.unwrap(),
            custom_theme_css: patch.custom_theme_css.unwrap(),
            mobile_sticker_animation_value: patch.mobile_sticker_animation_value.unwrap(),
            channel_typing_indicator_mode: patch.channel_typing_indicator_mode.unwrap(),
            dm_message_preview_mode: patch.dm_message_preview_mode.unwrap(),
            hdr_display_mode: patch.hdr_display_mode.unwrap(),
            ..Default::default()
        };
        assert_eq!(to_message(read), sent);
    }
}
