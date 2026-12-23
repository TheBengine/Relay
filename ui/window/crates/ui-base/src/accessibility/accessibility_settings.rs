// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/Accessibility.ts: what can be set, and the defaults

use super::message_group_spacing::*;
use super::motion_preferences_machine::StickerAnimation;
use view::prelude::*;

pub const DEFAULT_FONT_SIZE_PX: f64 = 16.0;

/// How much of the last message the list of private conversations shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum DmMessagePreviewMode {
    All = 0,
    UnreadOnly = 1,
    None = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ChannelTypingIndicatorMode {
    Avatars = 0,
    IndicatorOnly = 1,
    Hidden = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum HdrDisplayMode {
    Full,
    Standard,
}

macro_rules! settings {
    ($($(#[$meta:meta])* $name:ident: $ty:ty = $default:expr;)*) => {
        /// Every setting at one moment.
        #[derive(Clone, PartialEq, Debug)]
        pub struct AccessibilitySettings { $($(#[$meta])* pub $name: $ty,)* }

        impl Default for AccessibilitySettings {
            fn default() -> Self { Self { $($name: $default,)* } }
        }

        /// The settings to change: `AccessibilityPatch { font_size: Some(18.0), ..Default::default() }`.
        #[derive(Clone, PartialEq, Debug, Default)]
        pub struct AccessibilityPatch { $(pub $name: Option<$ty>,)* }

        pub(super) struct Observed { $(pub $name: Obs<$ty>,)* }

        impl Observed {
            pub fn new(settings: AccessibilitySettings) -> Self {
                Self { $($name: Obs::new(settings.$name),)* }
            }
            pub fn snapshot(&self) -> AccessibilitySettings {
                AccessibilitySettings { $($name: self.$name.get(),)* }
            }
            /// Writes what the patch has.
            pub fn assign(&self, patch: AccessibilityPatch) {
                $(if let Some(value) = patch.$name { self.$name.set(value); })*
            }
        }

        impl super::accessibility_store::Accessibility {
            $($(#[$meta])* pub fn $name(&self) -> $ty { self.settings.$name.get() })*
        }
    };
}

settings! {
    saturation_factor: f64 = 1.0;
    always_underline_links: bool = false;
    dim_strikethrough_text: bool = true;
    enable_text_selection: bool = false;
    show_message_send_button: bool = false;
    show_textarea_focus_ring: bool = true;
    hide_keyboard_hints: bool = false;
    sync_reduced_motion_with_system: bool = true;
    reduced_motion_override: Option<bool> = None;
    enable_smooth_scrolling: bool = true;
    keep_animated_emoji_under_reduced_motion: bool = false;
    keep_gif_auto_play_under_reduced_motion: bool = false;
    keep_sticker_animation_under_reduced_motion: bool = false;
    message_group_spacing: f64 = COMFY_MESSAGE_GROUP_SPACING_DEFAULT;
    compact_message_group_spacing: f64 = COMPACT_MESSAGE_GROUP_SPACING_DEFAULT;
    message_gutter: f64 = DEFAULT_MESSAGE_GUTTER_PX;
    font_size: f64 = DEFAULT_FONT_SIZE_PX;
    show_user_avatars_in_compact_mode: bool = false;
    /// The `mobile_` settings change nothing here; they are kept for the account's other devices.
    mobile_sticker_animation_overridden: bool = false;
    mobile_gif_auto_play_overridden: bool = false;
    mobile_animate_emoji_overridden: bool = false;
    mobile_sticker_animation_value: StickerAnimation = StickerAnimation::AnimateOnInteraction;
    mobile_gif_auto_play_value: bool = false;
    mobile_animate_emoji_value: bool = true;
    auto_send_klipy_gifs: bool = true;
    show_gif_button: bool = true;
    show_memes_button: bool = true;
    show_stickers_button: bool = true;
    show_emoji_button: bool = true;
    show_media_favorite_button: bool = true;
    show_media_download_button: bool = true;
    show_media_delete_button: bool = true;
    show_suppress_embeds_button: bool = true;
    show_gif_indicator: bool = true;
    animate_gif_picker: bool = true;
    show_attachment_expiry_indicator: bool = true;
    channel_typing_indicator_mode: ChannelTypingIndicatorMode = ChannelTypingIndicatorMode::Avatars;
    show_message_action_bar: bool = true;
    show_message_action_bar_quick_reactions: bool = true;
    show_message_action_bar_shift_expand: bool = true;
    show_message_action_bar_only_more_button: bool = false;
    show_default_emojis_in_expression_autocomplete: bool = true;
    show_custom_emojis_in_expression_autocomplete: bool = true;
    show_stickers_in_expression_autocomplete: bool = true;
    show_memes_in_expression_autocomplete: bool = true;
    voice_channel_join_requires_double_click: bool = false;
    custom_theme_css: Option<Str> = None;
    custom_theme_css_sync_across_devices: bool = false;
    show_favorites: bool = true;
    zoom_level: f64 = 1.0;
    dm_message_preview_mode: DmMessagePreviewMode = DmMessagePreviewMode::None;
    enable_tts_command: bool = true;
    tts_rate: f64 = 1.0;
    screen_reader_announce_new_messages: bool = false;
    show_faded_unread_on_muted_channels: bool = false;
    show_context_menu_shortcuts: bool = false;
    confirm_before_starting_calls: bool = true;
    confirm_before_joining_voice_channels: bool = false;
    hdr_display_mode: HdrDisplayMode = HdrDisplayMode::Full;
    preserve_edit_draft: bool = false;
    stay_interactive_when_unfocused: bool = false;
    scroll_to_bottom_on_message_send: bool = true;
    message_double_click_actions: bool = false;
    sequential_file_send: bool = false;
    show_neko: bool = false;
    keep_neko_still: bool = false;
    show_video_seek_preview_thumbnails: bool = false;
}
