// SPDX-License-Identifier: AGPL-3.0-or-later
// Written by scripts/preferences.mjs from packages/schema/src/gen/fluxer/user/preferences/v1. Do not edit.

//! The preferences message. `Option` is a value that may be missing; the others are left out while they are zero or empty.
//! Make one with `PrivacyPreferences { show_active_now: Some(true), ..Default::default() }`.

use super::proto::{Message, Reader, Result, Unknown, Writer};
use super::Field;
use base::Str;
use indexmap::IndexMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChannelTypingIndicatorMode(pub i32);
super::proto::open_enum!(ChannelTypingIndicatorMode);
impl ChannelTypingIndicatorMode {
    pub const UNSPECIFIED: Self = Self(0);
    pub const AVATARS: Self = Self(1);
    pub const INDICATOR_ONLY: Self = Self(2);
    pub const HIDDEN: Self = Self(3);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DmMessagePreviewMode(pub i32);
super::proto::open_enum!(DmMessagePreviewMode);
impl DmMessagePreviewMode {
    pub const UNSPECIFIED: Self = Self(0);
    pub const ALL: Self = Self(1);
    pub const UNREAD_ONLY: Self = Self(2);
    pub const NONE: Self = Self(3);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HdrDisplayMode(pub i32);
super::proto::open_enum!(HdrDisplayMode);
impl HdrDisplayMode {
    pub const UNSPECIFIED: Self = Self(0);
    pub const FULL: Self = Self(1);
    pub const STANDARD: Self = Self(2);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EmojiPickerLayout(pub i32);
super::proto::open_enum!(EmojiPickerLayout);
impl EmojiPickerLayout {
    pub const UNSPECIFIED: Self = Self(0);
    pub const LIST: Self = Self(1);
    pub const GRID: Self = Self(2);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StickerPickerViewMode(pub i32);
super::proto::open_enum!(StickerPickerViewMode);
impl StickerPickerViewMode {
    pub const UNSPECIFIED: Self = Self(0);
    pub const COZY: Self = Self(1);
    pub const COMPACT: Self = Self(2);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PermissionLayoutMode(pub i32);
super::proto::open_enum!(PermissionLayoutMode);
impl PermissionLayoutMode {
    pub const UNSPECIFIED: Self = Self(0);
    pub const COMFY: Self = Self(1);
    pub const DENSE: Self = Self(2);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PermissionGridMode(pub i32);
super::proto::open_enum!(PermissionGridMode);
impl PermissionGridMode {
    pub const UNSPECIFIED: Self = Self(0);
    pub const SINGLE: Self = Self(1);
    pub const GRID: Self = Self(2);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GuildMemberViewMode(pub i32);
super::proto::open_enum!(GuildMemberViewMode);
impl GuildMemberViewMode {
    pub const UNSPECIFIED: Self = Self(0);
    pub const TABLE: Self = Self(1);
    pub const GRID: Self = Self(2);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MfaMethod(pub i32);
super::proto::open_enum!(MfaMethod);
impl MfaMethod {
    pub const UNSPECIFIED: Self = Self(0);
    pub const TOTP: Self = Self(1);
    pub const WEBAUTHN: Self = Self(3);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DoubleTapAction(pub i32);
super::proto::open_enum!(DoubleTapAction);
impl DoubleTapAction {
    pub const UNSPECIFIED: Self = Self(0);
    pub const REACT: Self = Self(1);
    pub const EDIT: Self = Self(2);
    pub const NONE: Self = Self(3);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SwipeAction(pub i32);
super::proto::open_enum!(SwipeAction);
impl SwipeAction {
    pub const UNSPECIFIED: Self = Self(0);
    pub const CHANNEL_DETAILS: Self = Self(1);
    pub const REPLY: Self = Self(2);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SyncedPreferences {
    pub accessibility: Option<Rc<AccessibilitySettings>>,
    pub accessibility_overrides: Option<Rc<AccessibilityOverrides>>,
    pub textual_preview: Option<Rc<TextualPreviewSettings>>,
    pub emoji_picker: Option<Rc<EmojiPickerState>>,
    pub sticker_picker: Option<Rc<StickerPickerState>>,
    pub memes_picker: Option<Rc<MemesPickerState>>,
    pub emoji: Option<Rc<EmojiState>>,
    pub emoji_sticker_layout: Option<Rc<EmojiStickerLayoutSettings>>,
    pub favorite_gifs: Option<Rc<FavoriteGifSettings>>,
    pub favorites: Option<Rc<FavoritesState>>,
    pub recent_mentions: Option<Rc<RecentMentionsSettings>>,
    pub sidebar: Option<Rc<SidebarPreferences>>,
    pub member_list: Option<Rc<MemberListState>>,
    pub unread_channels: Option<Rc<UnreadChannelsState>>,
    pub mention_frecency: Option<Rc<MentionFrecencyState>>,
    pub nagbars: Option<Rc<NagbarDismissals>>,
    pub dismissed_upsells: Option<Rc<DismissedUpsells>>,
    pub guild_nsfw_agreements: Option<Rc<GuildNsfwAgreements>>,
    pub whats_new: Option<Rc<WhatsNewState>>,
    pub privacy: Option<Rc<PrivacyPreferences>>,
    pub local_spam_overrides: Option<Rc<LocalUserSpamOverrides>>,
    pub sanitize_urls: bool,
    pub sound: Option<Rc<SoundSettings>>,
    pub spellcheck: Option<Rc<SpellcheckSettings>>,
    pub search_engines: Option<Rc<SearchEngineSettings>>,
    pub permission_layout: Option<Rc<PermissionLayoutSettings>>,
    pub guild_member_layout: Option<Rc<GuildMemberLayoutSettings>>,
    pub guild_folders: Option<Rc<GuildFolderExpandedState>>,
    pub hidden_guild_buttons: Option<Rc<HiddenGuildListButtons>>,
    pub keyboard_mode_intro: Option<Rc<KeyboardModeIntroState>>,
    pub input_monitoring: Option<Rc<InputMonitoringPromptsState>>,
    pub voice_prompts: Option<Rc<VoicePromptsState>>,
    pub sudo_prompt: Option<Rc<SudoPromptState>>,
    pub keybinds: Option<Rc<KeybindSettings>>,
    pub chat_input: Option<Rc<ChatInputSettings>>,
    pub save_camera_uploads_to_device: Option<bool>,
    pub double_tap_reaction: Option<Rc<ReactionEmoji>>,
    pub channel_frecency: Option<Rc<ChannelFrecencyState>>,
    pub announcement_prompts: Option<Rc<AnnouncementPromptsState>>,
    pub double_tap_action: DoubleTapAction,
    pub swipe_right_to_left_action: SwipeAction,
    pub unknown: Unknown,
}
impl Message for SyncedPreferences {
    fn write(&self, to: &mut Writer) {
        to.message(1, self.accessibility.as_deref());
        to.message(2, self.accessibility_overrides.as_deref());
        to.message(3, self.textual_preview.as_deref());
        to.message(20, self.emoji_picker.as_deref());
        to.message(21, self.sticker_picker.as_deref());
        to.message(22, self.memes_picker.as_deref());
        to.message(23, self.emoji.as_deref());
        to.message(24, self.emoji_sticker_layout.as_deref());
        to.message(25, self.favorite_gifs.as_deref());
        to.message(40, self.favorites.as_deref());
        to.message(41, self.recent_mentions.as_deref());
        to.message(42, self.sidebar.as_deref());
        to.message(43, self.member_list.as_deref());
        to.message(44, self.unread_channels.as_deref());
        to.message(45, self.mention_frecency.as_deref());
        to.message(60, self.nagbars.as_deref());
        to.message(61, self.dismissed_upsells.as_deref());
        to.message(62, self.guild_nsfw_agreements.as_deref());
        to.message(63, self.whats_new.as_deref());
        to.message(80, self.privacy.as_deref());
        to.message(81, self.local_spam_overrides.as_deref());
        to.implicit(82, &self.sanitize_urls);
        to.message(100, self.sound.as_deref());
        to.message(101, self.spellcheck.as_deref());
        to.message(102, self.search_engines.as_deref());
        to.message(103, self.permission_layout.as_deref());
        to.message(104, self.guild_member_layout.as_deref());
        to.message(105, self.guild_folders.as_deref());
        to.message(106, self.hidden_guild_buttons.as_deref());
        to.message(107, self.keyboard_mode_intro.as_deref());
        to.message(108, self.input_monitoring.as_deref());
        to.message(109, self.voice_prompts.as_deref());
        to.message(110, self.sudo_prompt.as_deref());
        to.message(111, self.keybinds.as_deref());
        to.message(112, self.chat_input.as_deref());
        to.optional(113, &self.save_camera_uploads_to_device);
        to.message(114, self.double_tap_reaction.as_deref());
        to.message(115, self.channel_frecency.as_deref());
        to.message(116, self.announcement_prompts.as_deref());
        to.implicit(117, &self.double_tap_action);
        to.implicit(118, &self.swipe_right_to_left_action);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.message(Rc::make_mut(self.accessibility.get_or_insert_default()))?,
            2 => from.message(Rc::make_mut(self.accessibility_overrides.get_or_insert_default()))?,
            3 => from.message(Rc::make_mut(self.textual_preview.get_or_insert_default()))?,
            20 => from.message(Rc::make_mut(self.emoji_picker.get_or_insert_default()))?,
            21 => from.message(Rc::make_mut(self.sticker_picker.get_or_insert_default()))?,
            22 => from.message(Rc::make_mut(self.memes_picker.get_or_insert_default()))?,
            23 => from.message(Rc::make_mut(self.emoji.get_or_insert_default()))?,
            24 => from.message(Rc::make_mut(self.emoji_sticker_layout.get_or_insert_default()))?,
            25 => from.message(Rc::make_mut(self.favorite_gifs.get_or_insert_default()))?,
            40 => from.message(Rc::make_mut(self.favorites.get_or_insert_default()))?,
            41 => from.message(Rc::make_mut(self.recent_mentions.get_or_insert_default()))?,
            42 => from.message(Rc::make_mut(self.sidebar.get_or_insert_default()))?,
            43 => from.message(Rc::make_mut(self.member_list.get_or_insert_default()))?,
            44 => from.message(Rc::make_mut(self.unread_channels.get_or_insert_default()))?,
            45 => from.message(Rc::make_mut(self.mention_frecency.get_or_insert_default()))?,
            60 => from.message(Rc::make_mut(self.nagbars.get_or_insert_default()))?,
            61 => from.message(Rc::make_mut(self.dismissed_upsells.get_or_insert_default()))?,
            62 => from.message(Rc::make_mut(self.guild_nsfw_agreements.get_or_insert_default()))?,
            63 => from.message(Rc::make_mut(self.whats_new.get_or_insert_default()))?,
            80 => from.message(Rc::make_mut(self.privacy.get_or_insert_default()))?,
            81 => from.message(Rc::make_mut(self.local_spam_overrides.get_or_insert_default()))?,
            82 => self.sanitize_urls = from.scalar()?,
            100 => from.message(Rc::make_mut(self.sound.get_or_insert_default()))?,
            101 => from.message(Rc::make_mut(self.spellcheck.get_or_insert_default()))?,
            102 => from.message(Rc::make_mut(self.search_engines.get_or_insert_default()))?,
            103 => from.message(Rc::make_mut(self.permission_layout.get_or_insert_default()))?,
            104 => from.message(Rc::make_mut(self.guild_member_layout.get_or_insert_default()))?,
            105 => from.message(Rc::make_mut(self.guild_folders.get_or_insert_default()))?,
            106 => from.message(Rc::make_mut(self.hidden_guild_buttons.get_or_insert_default()))?,
            107 => from.message(Rc::make_mut(self.keyboard_mode_intro.get_or_insert_default()))?,
            108 => from.message(Rc::make_mut(self.input_monitoring.get_or_insert_default()))?,
            109 => from.message(Rc::make_mut(self.voice_prompts.get_or_insert_default()))?,
            110 => from.message(Rc::make_mut(self.sudo_prompt.get_or_insert_default()))?,
            111 => from.message(Rc::make_mut(self.keybinds.get_or_insert_default()))?,
            112 => from.message(Rc::make_mut(self.chat_input.get_or_insert_default()))?,
            113 => self.save_camera_uploads_to_device = Some(from.scalar()?),
            114 => from.message(Rc::make_mut(self.double_tap_reaction.get_or_insert_default()))?,
            115 => from.message(Rc::make_mut(self.channel_frecency.get_or_insert_default()))?,
            116 => from.message(Rc::make_mut(self.announcement_prompts.get_or_insert_default()))?,
            117 => self.double_tap_action = from.scalar()?,
            118 => self.swipe_right_to_left_action = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccessibilitySettings {
    pub saturation_factor: Option<f64>,
    pub always_underline_links: bool,
    pub enable_text_selection: Option<bool>,
    pub show_message_send_button: Option<bool>,
    pub show_textarea_focus_ring: Option<bool>,
    pub hide_keyboard_hints: bool,
    pub escape_exits_keyboard_mode: Option<bool>,
    pub sync_reduced_motion_with_system: Option<bool>,
    pub reduced_motion_override: Option<bool>,
    pub message_group_spacing: Option<f64>,
    pub message_gutter: Option<f64>,
    pub font_size: Option<f64>,
    pub show_user_avatars_in_compact_mode: Option<bool>,
    pub mobile_sticker_animation_overridden: bool,
    pub mobile_gif_autoplay_overridden: bool,
    pub mobile_animate_emoji_overridden: bool,
    pub mobile_sticker_animation_value: Option<i32>,
    pub mobile_gif_autoplay_value: Option<bool>,
    pub mobile_animate_emoji_value: Option<bool>,
    pub auto_send_klipy_gifs: bool,
    pub show_gif_button: Option<bool>,
    pub show_memes_button: Option<bool>,
    pub show_stickers_button: Option<bool>,
    pub show_emoji_button: Option<bool>,
    pub show_media_favorite_button: Option<bool>,
    pub show_media_download_button: Option<bool>,
    pub show_media_delete_button: Option<bool>,
    pub show_suppress_embeds_button: Option<bool>,
    pub show_gif_indicator: Option<bool>,
    pub show_attachment_expiry_indicator: Option<bool>,
    pub channel_typing_indicator_mode: ChannelTypingIndicatorMode,
    pub show_selected_channel_typing_indicator: Option<bool>,
    pub show_message_action_bar: Option<bool>,
    pub show_message_action_bar_quick_reactions: Option<bool>,
    pub show_message_action_bar_shift_expand: Option<bool>,
    pub show_message_action_bar_only_more_button: Option<bool>,
    pub show_default_emojis_in_autocomplete: Option<bool>,
    pub show_custom_emojis_in_autocomplete: Option<bool>,
    pub show_stickers_in_autocomplete: Option<bool>,
    pub show_memes_in_autocomplete: Option<bool>,
    pub voice_channel_join_requires_double_click: Option<bool>,
    pub custom_theme_css: Option<Str>,
    pub show_favorites: Option<bool>,
    pub zoom_level: Option<f64>,
    pub dm_message_preview_mode: DmMessagePreviewMode,
    pub enable_tts_command: Option<bool>,
    pub tts_rate: Option<f64>,
    pub show_faded_unread_on_muted_channels: Option<bool>,
    pub show_context_menu_shortcuts: Option<bool>,
    pub confirm_before_starting_calls: Option<bool>,
    pub hdr_display_mode: HdrDisplayMode,
    pub preserve_edit_draft: Option<bool>,
    pub stay_interactive_when_unfocused: Option<bool>,
    pub confirm_before_joining_voice_channels: Option<bool>,
    pub screen_reader_announce_new_messages: Option<bool>,
    pub first_click_pass_through_when_unfocused: Option<bool>,
    pub compact_message_group_spacing: Option<f64>,
    pub scroll_to_bottom_on_message_send: Option<bool>,
    pub dim_strikethrough_text: Option<bool>,
    pub sequential_file_send: Option<bool>,
    pub mobile_splash_zoom_animation: Option<bool>,
    pub message_double_click_actions: Option<bool>,
    pub announce_call_joins_and_leaves: Option<bool>,
    pub animate_gif_picker: Option<bool>,
    pub unknown: Unknown,
}
impl Message for AccessibilitySettings {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.saturation_factor);
        to.implicit(2, &self.always_underline_links);
        to.optional(3, &self.enable_text_selection);
        to.optional(4, &self.show_message_send_button);
        to.optional(5, &self.show_textarea_focus_ring);
        to.implicit(6, &self.hide_keyboard_hints);
        to.optional(7, &self.escape_exits_keyboard_mode);
        to.optional(8, &self.sync_reduced_motion_with_system);
        to.optional(9, &self.reduced_motion_override);
        to.optional(10, &self.message_group_spacing);
        to.optional(11, &self.message_gutter);
        to.optional(12, &self.font_size);
        to.optional(13, &self.show_user_avatars_in_compact_mode);
        to.implicit(14, &self.mobile_sticker_animation_overridden);
        to.implicit(15, &self.mobile_gif_autoplay_overridden);
        to.implicit(16, &self.mobile_animate_emoji_overridden);
        to.optional(17, &self.mobile_sticker_animation_value);
        to.optional(18, &self.mobile_gif_autoplay_value);
        to.optional(19, &self.mobile_animate_emoji_value);
        to.implicit(20, &self.auto_send_klipy_gifs);
        to.optional(21, &self.show_gif_button);
        to.optional(22, &self.show_memes_button);
        to.optional(23, &self.show_stickers_button);
        to.optional(24, &self.show_emoji_button);
        to.optional(25, &self.show_media_favorite_button);
        to.optional(26, &self.show_media_download_button);
        to.optional(27, &self.show_media_delete_button);
        to.optional(28, &self.show_suppress_embeds_button);
        to.optional(29, &self.show_gif_indicator);
        to.optional(30, &self.show_attachment_expiry_indicator);
        to.implicit(32, &self.channel_typing_indicator_mode);
        to.optional(33, &self.show_selected_channel_typing_indicator);
        to.optional(34, &self.show_message_action_bar);
        to.optional(35, &self.show_message_action_bar_quick_reactions);
        to.optional(36, &self.show_message_action_bar_shift_expand);
        to.optional(37, &self.show_message_action_bar_only_more_button);
        to.optional(38, &self.show_default_emojis_in_autocomplete);
        to.optional(39, &self.show_custom_emojis_in_autocomplete);
        to.optional(40, &self.show_stickers_in_autocomplete);
        to.optional(41, &self.show_memes_in_autocomplete);
        to.optional(44, &self.voice_channel_join_requires_double_click);
        to.optional(45, &self.custom_theme_css);
        to.optional(46, &self.show_favorites);
        to.optional(47, &self.zoom_level);
        to.implicit(48, &self.dm_message_preview_mode);
        to.optional(49, &self.enable_tts_command);
        to.optional(50, &self.tts_rate);
        to.optional(51, &self.show_faded_unread_on_muted_channels);
        to.optional(52, &self.show_context_menu_shortcuts);
        to.optional(53, &self.confirm_before_starting_calls);
        to.implicit(54, &self.hdr_display_mode);
        to.optional(55, &self.preserve_edit_draft);
        to.optional(56, &self.stay_interactive_when_unfocused);
        to.optional(57, &self.confirm_before_joining_voice_channels);
        to.optional(58, &self.screen_reader_announce_new_messages);
        to.optional(59, &self.first_click_pass_through_when_unfocused);
        to.optional(60, &self.compact_message_group_spacing);
        to.optional(61, &self.scroll_to_bottom_on_message_send);
        to.optional(62, &self.dim_strikethrough_text);
        to.optional(63, &self.sequential_file_send);
        to.optional(64, &self.mobile_splash_zoom_animation);
        to.optional(66, &self.message_double_click_actions);
        to.optional(67, &self.announce_call_joins_and_leaves);
        to.optional(68, &self.animate_gif_picker);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.saturation_factor = Some(from.scalar()?),
            2 => self.always_underline_links = from.scalar()?,
            3 => self.enable_text_selection = Some(from.scalar()?),
            4 => self.show_message_send_button = Some(from.scalar()?),
            5 => self.show_textarea_focus_ring = Some(from.scalar()?),
            6 => self.hide_keyboard_hints = from.scalar()?,
            7 => self.escape_exits_keyboard_mode = Some(from.scalar()?),
            8 => self.sync_reduced_motion_with_system = Some(from.scalar()?),
            9 => self.reduced_motion_override = Some(from.scalar()?),
            10 => self.message_group_spacing = Some(from.scalar()?),
            11 => self.message_gutter = Some(from.scalar()?),
            12 => self.font_size = Some(from.scalar()?),
            13 => self.show_user_avatars_in_compact_mode = Some(from.scalar()?),
            14 => self.mobile_sticker_animation_overridden = from.scalar()?,
            15 => self.mobile_gif_autoplay_overridden = from.scalar()?,
            16 => self.mobile_animate_emoji_overridden = from.scalar()?,
            17 => self.mobile_sticker_animation_value = Some(from.scalar()?),
            18 => self.mobile_gif_autoplay_value = Some(from.scalar()?),
            19 => self.mobile_animate_emoji_value = Some(from.scalar()?),
            20 => self.auto_send_klipy_gifs = from.scalar()?,
            21 => self.show_gif_button = Some(from.scalar()?),
            22 => self.show_memes_button = Some(from.scalar()?),
            23 => self.show_stickers_button = Some(from.scalar()?),
            24 => self.show_emoji_button = Some(from.scalar()?),
            25 => self.show_media_favorite_button = Some(from.scalar()?),
            26 => self.show_media_download_button = Some(from.scalar()?),
            27 => self.show_media_delete_button = Some(from.scalar()?),
            28 => self.show_suppress_embeds_button = Some(from.scalar()?),
            29 => self.show_gif_indicator = Some(from.scalar()?),
            30 => self.show_attachment_expiry_indicator = Some(from.scalar()?),
            32 => self.channel_typing_indicator_mode = from.scalar()?,
            33 => self.show_selected_channel_typing_indicator = Some(from.scalar()?),
            34 => self.show_message_action_bar = Some(from.scalar()?),
            35 => self.show_message_action_bar_quick_reactions = Some(from.scalar()?),
            36 => self.show_message_action_bar_shift_expand = Some(from.scalar()?),
            37 => self.show_message_action_bar_only_more_button = Some(from.scalar()?),
            38 => self.show_default_emojis_in_autocomplete = Some(from.scalar()?),
            39 => self.show_custom_emojis_in_autocomplete = Some(from.scalar()?),
            40 => self.show_stickers_in_autocomplete = Some(from.scalar()?),
            41 => self.show_memes_in_autocomplete = Some(from.scalar()?),
            44 => self.voice_channel_join_requires_double_click = Some(from.scalar()?),
            45 => self.custom_theme_css = Some(from.scalar()?),
            46 => self.show_favorites = Some(from.scalar()?),
            47 => self.zoom_level = Some(from.scalar()?),
            48 => self.dm_message_preview_mode = from.scalar()?,
            49 => self.enable_tts_command = Some(from.scalar()?),
            50 => self.tts_rate = Some(from.scalar()?),
            51 => self.show_faded_unread_on_muted_channels = Some(from.scalar()?),
            52 => self.show_context_menu_shortcuts = Some(from.scalar()?),
            53 => self.confirm_before_starting_calls = Some(from.scalar()?),
            54 => self.hdr_display_mode = from.scalar()?,
            55 => self.preserve_edit_draft = Some(from.scalar()?),
            56 => self.stay_interactive_when_unfocused = Some(from.scalar()?),
            57 => self.confirm_before_joining_voice_channels = Some(from.scalar()?),
            58 => self.screen_reader_announce_new_messages = Some(from.scalar()?),
            59 => self.first_click_pass_through_when_unfocused = Some(from.scalar()?),
            60 => self.compact_message_group_spacing = Some(from.scalar()?),
            61 => self.scroll_to_bottom_on_message_send = Some(from.scalar()?),
            62 => self.dim_strikethrough_text = Some(from.scalar()?),
            63 => self.sequential_file_send = Some(from.scalar()?),
            64 => self.mobile_splash_zoom_animation = Some(from.scalar()?),
            66 => self.message_double_click_actions = Some(from.scalar()?),
            67 => self.announce_call_joins_and_leaves = Some(from.scalar()?),
            68 => self.animate_gif_picker = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccessibilityOverrides {
    pub gif_autoplay_dirty: bool,
    pub animate_emoji_dirty: bool,
    pub animate_stickers_dirty: bool,
    pub unknown: Unknown,
}
impl Message for AccessibilityOverrides {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.gif_autoplay_dirty);
        to.implicit(2, &self.animate_emoji_dirty);
        to.implicit(3, &self.animate_stickers_dirty);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.gif_autoplay_dirty = from.scalar()?,
            2 => self.animate_emoji_dirty = from.scalar()?,
            3 => self.animate_stickers_dirty = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextualPreviewSettings {
    pub wrap_text: bool,
    pub unknown: Unknown,
}
impl Message for TextualPreviewSettings {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.wrap_text);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.wrap_text = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmojiPickerState {
    pub usage: IndexMap<Str, UsageStat>,
    pub favorite_emoji_ids: Vec<Str>,
    pub collapsed_category_ids: Vec<Str>,
    pub reaction_usage: IndexMap<Str, UsageStat>,
    pub unknown: Unknown,
}
impl Message for EmojiPickerState {
    fn write(&self, to: &mut Writer) {
        to.message_map(1, &self.usage);
        to.list(2, &self.favorite_emoji_ids);
        to.list(3, &self.collapsed_category_ids);
        to.message_map(4, &self.reaction_usage);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.message_map(&mut self.usage)?,
            2 => from.list(wire, &mut self.favorite_emoji_ids)?,
            3 => from.list(wire, &mut self.collapsed_category_ids)?,
            4 => from.message_map(&mut self.reaction_usage)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageStat {
    pub count: u32,
    pub last_used_ms: i64,
    pub score: f64,
    pub recent_uses_ms: Vec<i64>,
    pub unknown: Unknown,
}
impl Message for UsageStat {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.count);
        to.implicit(2, &self.last_used_ms);
        to.implicit(3, &self.score);
        to.list(4, &self.recent_uses_ms);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.count = from.scalar()?,
            2 => self.last_used_ms = from.scalar()?,
            3 => self.score = from.scalar()?,
            4 => from.list(wire, &mut self.recent_uses_ms)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StickerPickerState {
    pub usage: IndexMap<Str, UsageStat>,
    pub favorite_sticker_ids: Vec<Str>,
    pub collapsed_category_ids: Vec<Str>,
    pub unknown: Unknown,
}
impl Message for StickerPickerState {
    fn write(&self, to: &mut Writer) {
        to.message_map(1, &self.usage);
        to.list(2, &self.favorite_sticker_ids);
        to.list(3, &self.collapsed_category_ids);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.message_map(&mut self.usage)?,
            2 => from.list(wire, &mut self.favorite_sticker_ids)?,
            3 => from.list(wire, &mut self.collapsed_category_ids)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemesPickerState {
    pub usage: IndexMap<Str, UsageStat>,
    pub favorite_meme_ids: Vec<Str>,
    pub collapsed_category_ids: Vec<Str>,
    pub unknown: Unknown,
}
impl Message for MemesPickerState {
    fn write(&self, to: &mut Writer) {
        to.message_map(1, &self.usage);
        to.list(2, &self.favorite_meme_ids);
        to.list(3, &self.collapsed_category_ids);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.message_map(&mut self.usage)?,
            2 => from.list(wire, &mut self.favorite_meme_ids)?,
            3 => from.list(wire, &mut self.collapsed_category_ids)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmojiState {
    pub skin_tone: Str,
    pub unknown: Unknown,
}
impl Message for EmojiState {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.skin_tone);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.skin_tone = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmojiStickerLayoutSettings {
    pub emoji_layout: EmojiPickerLayout,
    pub sticker_view_mode: StickerPickerViewMode,
    pub unknown: Unknown,
}
impl Message for EmojiStickerLayoutSettings {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.emoji_layout);
        to.implicit(2, &self.sticker_view_mode);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.emoji_layout = from.scalar()?,
            2 => self.sticker_view_mode = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FavoriteGifSettings {
    pub entries: Vec<FavoriteGifEntry>,
    pub save_as_saved_media: bool,
    pub seen_first_time_prompt: bool,
    pub unknown: Unknown,
}
impl Message for FavoriteGifSettings {
    fn write(&self, to: &mut Writer) {
        to.messages(1, &self.entries);
        to.implicit(2, &self.save_as_saved_media);
        to.implicit(3, &self.seen_first_time_prompt);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.messages(&mut self.entries)?,
            2 => self.save_as_saved_media = from.scalar()?,
            3 => self.seen_first_time_prompt = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FavoriteGifEntry {
    pub url: Str,
    pub proxy_url: Str,
    pub width: u32,
    pub height: u32,
    pub media: IndexMap<Str, FavoriteGifMediaFormat>,
    pub content_type: Str,
    pub placeholder: Str,
    pub unknown: Unknown,
}
impl Message for FavoriteGifEntry {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.url);
        to.implicit(2, &self.proxy_url);
        to.implicit(3, &self.width);
        to.implicit(4, &self.height);
        to.message_map(5, &self.media);
        to.implicit(6, &self.content_type);
        to.implicit(7, &self.placeholder);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.url = from.scalar()?,
            2 => self.proxy_url = from.scalar()?,
            3 => self.width = from.scalar()?,
            4 => self.height = from.scalar()?,
            5 => from.message_map(&mut self.media)?,
            6 => self.content_type = from.scalar()?,
            7 => self.placeholder = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FavoriteGifMediaFormat {
    pub src: Str,
    pub proxy_src: Str,
    pub width: u32,
    pub height: u32,
    pub unknown: Unknown,
}
impl Message for FavoriteGifMediaFormat {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.src);
        to.implicit(2, &self.proxy_src);
        to.implicit(3, &self.width);
        to.implicit(4, &self.height);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.src = from.scalar()?,
            2 => self.proxy_src = from.scalar()?,
            3 => self.width = from.scalar()?,
            4 => self.height = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FavoritesState {
    pub channels: Vec<FavoriteChannel>,
    pub categories: Vec<FavoriteCategory>,
    pub collapsed_category_ids: Vec<Str>,
    pub hide_muted_channels: bool,
    pub muted: bool,
    pub unknown: Unknown,
}
impl Message for FavoritesState {
    fn write(&self, to: &mut Writer) {
        to.messages(1, &self.channels);
        to.messages(2, &self.categories);
        to.list(3, &self.collapsed_category_ids);
        to.implicit(4, &self.hide_muted_channels);
        to.implicit(5, &self.muted);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.messages(&mut self.channels)?,
            2 => from.messages(&mut self.categories)?,
            3 => from.list(wire, &mut self.collapsed_category_ids)?,
            4 => self.hide_muted_channels = from.scalar()?,
            5 => self.muted = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FavoriteChannel {
    pub channel_id: Str,
    pub guild_id: Str,
    pub parent_id: Option<Str>,
    pub position: i32,
    pub nickname: Option<Str>,
    pub unknown: Unknown,
}
impl Message for FavoriteChannel {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.channel_id);
        to.implicit(2, &self.guild_id);
        to.optional(3, &self.parent_id);
        to.implicit(4, &self.position);
        to.optional(5, &self.nickname);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.channel_id = from.scalar()?,
            2 => self.guild_id = from.scalar()?,
            3 => self.parent_id = Some(from.scalar()?),
            4 => self.position = from.scalar()?,
            5 => self.nickname = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FavoriteCategory {
    pub id: Str,
    pub name: Str,
    pub position: i32,
    pub unknown: Unknown,
}
impl Message for FavoriteCategory {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.id);
        to.implicit(2, &self.name);
        to.implicit(3, &self.position);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.id = from.scalar()?,
            2 => self.name = from.scalar()?,
            3 => self.position = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecentMentionsSettings {
    pub include_everyone: Option<bool>,
    pub include_roles: Option<bool>,
    pub include_guilds: Option<bool>,
    pub unknown: Unknown,
}
impl Message for RecentMentionsSettings {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.include_everyone);
        to.optional(2, &self.include_roles);
        to.optional(3, &self.include_guilds);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.include_everyone = Some(from.scalar()?),
            2 => self.include_roles = Some(from.scalar()?),
            3 => self.include_guilds = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SidebarPreferences {
    pub inline_dms_collapsed: bool,
    pub show_collapsed_unread_dms_badge: Option<bool>,
    pub show_incoming_friend_request_badge: Option<bool>,
    pub unknown: Unknown,
}
impl Message for SidebarPreferences {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.inline_dms_collapsed);
        to.optional(2, &self.show_collapsed_unread_dms_badge);
        to.optional(3, &self.show_incoming_friend_request_badge);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.inline_dms_collapsed = from.scalar()?,
            2 => self.show_collapsed_unread_dms_badge = Some(from.scalar()?),
            3 => self.show_incoming_friend_request_badge = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemberListState {
    pub members_open: Option<bool>,
    pub unknown: Unknown,
}
impl Message for MemberListState {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.members_open);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.members_open = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnreadChannelsState {
    pub collapsed_channel_ids: Vec<Str>,
    pub unknown: Unknown,
}
impl Message for UnreadChannelsState {
    fn write(&self, to: &mut Writer) {
        to.list(1, &self.collapsed_channel_ids);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.list(wire, &mut self.collapsed_channel_ids)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MentionFrecencyState {
    pub scopes: Vec<MentionFrecencyStateScope>,
    pub unknown: Unknown,
}
impl Message for MentionFrecencyState {
    fn write(&self, to: &mut Writer) {
        to.messages(1, &self.scopes);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.messages(&mut self.scopes)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MentionFrecencyStateScope {
    pub guild_id: Str,
    pub entries: Vec<MentionFrecencyStateEntry>,
    pub unknown: Unknown,
}
impl Message for MentionFrecencyStateScope {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.guild_id);
        to.messages(2, &self.entries);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.guild_id = from.scalar()?,
            2 => from.messages(&mut self.entries)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MentionFrecencyStateEntry {
    pub user_id: Str,
    pub count: u32,
    pub last_at_ms: i64,
    pub unknown: Unknown,
}
impl Message for MentionFrecencyStateEntry {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.user_id);
        to.implicit(2, &self.count);
        to.implicit(3, &self.last_at_ms);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.user_id = from.scalar()?,
            2 => self.count = from.scalar()?,
            3 => self.last_at_ms = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NagbarDismissals {
    pub ios_install: bool,
    pub pwa_install: bool,
    pub push_notification: bool,
    pub desktop_notification: bool,
    pub premium_grace_period: bool,
    pub premium_expired: bool,
    pub premium_onboarding: bool,
    pub premium_trial_expiring: bool,
    pub gift_inventory: bool,
    pub desktop_download: bool,
    pub guild_membership_cta: bool,
    pub visionary_mfa: bool,
    pub pending_bulk_deletion: IndexMap<Str, bool>,
    pub invites_disabled: IndexMap<Str, bool>,
    pub guild_mfa_requirement: IndexMap<Str, bool>,
    pub price_announcement: IndexMap<Str, bool>,
    pub legacy_price_opt_in: IndexMap<Str, bool>,
    pub android_app: bool,
    pub ios_app: bool,
    pub mobile_app: bool,
    pub unknown: Unknown,
}
impl Message for NagbarDismissals {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.ios_install);
        to.implicit(2, &self.pwa_install);
        to.implicit(3, &self.push_notification);
        to.implicit(4, &self.desktop_notification);
        to.implicit(5, &self.premium_grace_period);
        to.implicit(6, &self.premium_expired);
        to.implicit(7, &self.premium_onboarding);
        to.implicit(8, &self.premium_trial_expiring);
        to.implicit(9, &self.gift_inventory);
        to.implicit(10, &self.desktop_download);
        to.implicit(11, &self.guild_membership_cta);
        to.implicit(12, &self.visionary_mfa);
        to.map(15, &self.pending_bulk_deletion);
        to.map(16, &self.invites_disabled);
        to.map(17, &self.guild_mfa_requirement);
        to.map(18, &self.price_announcement);
        to.map(19, &self.legacy_price_opt_in);
        to.implicit(20, &self.android_app);
        to.implicit(21, &self.ios_app);
        to.implicit(22, &self.mobile_app);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.ios_install = from.scalar()?,
            2 => self.pwa_install = from.scalar()?,
            3 => self.push_notification = from.scalar()?,
            4 => self.desktop_notification = from.scalar()?,
            5 => self.premium_grace_period = from.scalar()?,
            6 => self.premium_expired = from.scalar()?,
            7 => self.premium_onboarding = from.scalar()?,
            8 => self.premium_trial_expiring = from.scalar()?,
            9 => self.gift_inventory = from.scalar()?,
            10 => self.desktop_download = from.scalar()?,
            11 => self.guild_membership_cta = from.scalar()?,
            12 => self.visionary_mfa = from.scalar()?,
            15 => from.map(&mut self.pending_bulk_deletion)?,
            16 => from.map(&mut self.invites_disabled)?,
            17 => from.map(&mut self.guild_mfa_requirement)?,
            18 => from.map(&mut self.price_announcement)?,
            19 => from.map(&mut self.legacy_price_opt_in)?,
            20 => self.android_app = from.scalar()?,
            21 => self.ios_app = from.scalar()?,
            22 => self.mobile_app = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DismissedUpsells {
    pub picker_premium: bool,
    pub unknown: Unknown,
}
impl Message for DismissedUpsells {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.picker_premium);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.picker_premium = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuildNsfwAgreements {
    pub agreed_channel_ids: Vec<Str>,
    pub agreed_guild_ids: Vec<Str>,
    pub agreed_category_ids: Vec<Str>,
    pub unknown: Unknown,
}
impl Message for GuildNsfwAgreements {
    fn write(&self, to: &mut Writer) {
        to.list(1, &self.agreed_channel_ids);
        to.list(2, &self.agreed_guild_ids);
        to.list(3, &self.agreed_category_ids);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.list(wire, &mut self.agreed_channel_ids)?,
            2 => from.list(wire, &mut self.agreed_guild_ids)?,
            3 => from.list(wire, &mut self.agreed_category_ids)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WhatsNewState {
    pub last_dismissed_entry_id: Option<Str>,
    pub unknown: Unknown,
}
impl Message for WhatsNewState {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.last_dismissed_entry_id);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.last_dismissed_entry_id = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrivacyPreferences {
    pub disable_stream_previews: bool,
    pub show_active_now: Option<bool>,
    pub preupload_message_attachments: Option<bool>,
    pub unknown: Unknown,
}
impl Message for PrivacyPreferences {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.disable_stream_previews);
        to.optional(2, &self.show_active_now);
        to.optional(3, &self.preupload_message_attachments);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.disable_stream_previews = from.scalar()?,
            2 => self.show_active_now = Some(from.scalar()?),
            3 => self.preupload_message_attachments = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalUserSpamOverrides {
    pub spammer_user_ids: Vec<Str>,
    pub not_spammer_user_ids: Vec<Str>,
    pub unknown: Unknown,
}
impl Message for LocalUserSpamOverrides {
    fn write(&self, to: &mut Writer) {
        to.list(1, &self.spammer_user_ids);
        to.list(2, &self.not_spammer_user_ids);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.list(wire, &mut self.spammer_user_ids)?,
            2 => from.list(wire, &mut self.not_spammer_user_ids)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundSettings {
    pub all_sounds_disabled: bool,
    pub master_volume: Option<f64>,
    pub disabled_sounds: IndexMap<Str, bool>,
    pub sound_overrides: IndexMap<Str, f64>,
    pub unknown: Unknown,
}
impl Message for SoundSettings {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.all_sounds_disabled);
        to.optional(2, &self.master_volume);
        to.map(3, &self.disabled_sounds);
        to.map(4, &self.sound_overrides);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.all_sounds_disabled = from.scalar()?,
            2 => self.master_volume = Some(from.scalar()?),
            3 => from.map(&mut self.disabled_sounds)?,
            4 => from.map(&mut self.sound_overrides)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpellcheckSettings {
    pub enabled: Option<bool>,
    pub languages: Vec<Str>,
    pub personal_dictionary: Vec<Str>,
    pub auto_detect: Option<bool>,
    pub engine: Option<Str>,
    pub unknown: Unknown,
}
impl Message for SpellcheckSettings {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.enabled);
        to.list(2, &self.languages);
        to.list(3, &self.personal_dictionary);
        to.optional(4, &self.auto_detect);
        to.optional(5, &self.engine);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.enabled = Some(from.scalar()?),
            2 => from.list(wire, &mut self.languages)?,
            3 => from.list(wire, &mut self.personal_dictionary)?,
            4 => self.auto_detect = Some(from.scalar()?),
            5 => self.engine = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchEngineSettings {
    pub text_search_engine_id: Option<Str>,
    pub reverse_image_search_engine_id: Option<Str>,
    pub translation_provider_id: Option<Str>,
    pub unknown: Unknown,
}
impl Message for SearchEngineSettings {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.text_search_engine_id);
        to.optional(2, &self.reverse_image_search_engine_id);
        to.optional(3, &self.translation_provider_id);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.text_search_engine_id = Some(from.scalar()?),
            2 => self.reverse_image_search_engine_id = Some(from.scalar()?),
            3 => self.translation_provider_id = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PermissionLayoutSettings {
    pub layout: PermissionLayoutMode,
    pub grid: PermissionGridMode,
    pub unknown: Unknown,
}
impl Message for PermissionLayoutSettings {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.layout);
        to.implicit(2, &self.grid);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.layout = from.scalar()?,
            2 => self.grid = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuildMemberLayoutSettings {
    pub mode: GuildMemberViewMode,
    pub unknown: Unknown,
}
impl Message for GuildMemberLayoutSettings {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.mode);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.mode = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuildFolderExpandedState {
    pub expanded_folder_ids: Vec<u64>,
    pub unknown: Unknown,
}
impl Message for GuildFolderExpandedState {
    fn write(&self, to: &mut Writer) {
        to.list(1, &self.expanded_folder_ids);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.list(wire, &mut self.expanded_folder_ids)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HiddenGuildListButtons {
    pub download_button: bool,
    pub help_button: bool,
    pub unknown: Unknown,
}
impl Message for HiddenGuildListButtons {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.download_button);
        to.implicit(2, &self.help_button);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.download_button = from.scalar()?,
            2 => self.help_button = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyboardModeIntroState {
    pub seen: bool,
    pub unknown: Unknown,
}
impl Message for KeyboardModeIntroState {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.seen);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.seen = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputMonitoringPromptsState {
    pub seen_cta: bool,
    pub unknown: Unknown,
}
impl Message for InputMonitoringPromptsState {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.seen_cta);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.seen_cta = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoicePromptsState {
    pub skip_hide_own_camera_confirm: bool,
    pub skip_hide_own_screenshare_confirm: bool,
    pub skip_p2p_join_confirm: bool,
    pub unknown: Unknown,
}
impl Message for VoicePromptsState {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.skip_hide_own_camera_confirm);
        to.implicit(2, &self.skip_hide_own_screenshare_confirm);
        to.implicit(3, &self.skip_p2p_join_confirm);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.skip_hide_own_camera_confirm = from.scalar()?,
            2 => self.skip_hide_own_screenshare_confirm = from.scalar()?,
            3 => self.skip_p2p_join_confirm = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SudoPromptState {
    pub last_used_mfa_method: Option<MfaMethod>,
    pub unknown: Unknown,
}
impl Message for SudoPromptState {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.last_used_mfa_method);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.last_used_mfa_method = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeybindSettings {
    pub custom_keybinds: Vec<CustomKeybind>,
    pub transmit_mode: Str,
    pub push_to_talk_release_delay_ms: Option<u32>,
    pub unknown: Unknown,
}
impl Message for KeybindSettings {
    fn write(&self, to: &mut Writer) {
        to.messages(1, &self.custom_keybinds);
        to.implicit(2, &self.transmit_mode);
        to.optional(3, &self.push_to_talk_release_delay_ms);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.messages(&mut self.custom_keybinds)?,
            2 => self.transmit_mode = from.scalar()?,
            3 => self.push_to_talk_release_delay_ms = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomKeybind {
    pub id: Str,
    pub action: Option<Str>,
    pub combo: Option<KeybindCombo>,
    pub enabled: bool,
    pub unknown: Unknown,
}
impl Message for CustomKeybind {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.id);
        to.optional(2, &self.action);
        to.message(3, self.combo.as_ref());
        to.implicit(4, &self.enabled);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.id = from.scalar()?,
            2 => self.action = Some(from.scalar()?),
            3 => from.message(self.combo.get_or_insert_default())?,
            4 => self.enabled = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeybindCombo {
    pub key: Str,
    pub code: Option<Str>,
    pub ctrl_or_meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    pub global: Option<bool>,
    pub enabled: Option<bool>,
    pub modifier_only: bool,
    pub both_sides: bool,
    pub mouse_button: Option<u32>,
    pub gamepad_button: Option<u32>,
    pub unknown: Unknown,
}
impl Message for KeybindCombo {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.key);
        to.optional(2, &self.code);
        to.implicit(3, &self.ctrl_or_meta);
        to.implicit(4, &self.ctrl);
        to.implicit(5, &self.alt);
        to.implicit(6, &self.shift);
        to.implicit(7, &self.meta);
        to.optional(8, &self.global);
        to.optional(9, &self.enabled);
        to.implicit(10, &self.modifier_only);
        to.implicit(11, &self.both_sides);
        to.optional(12, &self.mouse_button);
        to.optional(13, &self.gamepad_button);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.key = from.scalar()?,
            2 => self.code = Some(from.scalar()?),
            3 => self.ctrl_or_meta = from.scalar()?,
            4 => self.ctrl = from.scalar()?,
            5 => self.alt = from.scalar()?,
            6 => self.shift = from.scalar()?,
            7 => self.meta = from.scalar()?,
            8 => self.global = Some(from.scalar()?),
            9 => self.enabled = Some(from.scalar()?),
            10 => self.modifier_only = from.scalar()?,
            11 => self.both_sides = from.scalar()?,
            12 => self.mouse_button = Some(from.scalar()?),
            13 => self.gamepad_button = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatInputSettings {
    pub convert_emoticons: Option<bool>,
    pub unknown: Unknown,
}
impl Message for ChatInputSettings {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.convert_emoticons);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.convert_emoticons = Some(from.scalar()?),
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReactionEmoji {
    pub id: Option<Str>,
    pub name: Str,
    pub unknown: Unknown,
}
impl Message for ReactionEmoji {
    fn write(&self, to: &mut Writer) {
        to.optional(1, &self.id);
        to.implicit(2, &self.name);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.id = Some(from.scalar()?),
            2 => self.name = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChannelFrecencyState {
    pub usage: IndexMap<Str, ChannelFrecencyEntry>,
    pub unknown: Unknown,
}
impl Message for ChannelFrecencyState {
    fn write(&self, to: &mut Writer) {
        to.message_map(1, &self.usage);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => from.message_map(&mut self.usage)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChannelFrecencyEntry {
    pub total_uses: u32,
    pub recent_uses_ms: Vec<i64>,
    pub unknown: Unknown,
}
impl Message for ChannelFrecencyEntry {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.total_uses);
        to.list(2, &self.recent_uses_ms);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.total_uses = from.scalar()?,
            2 => from.list(wire, &mut self.recent_uses_ms)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnnouncementPromptsState {
    pub hide_publish_nudge: bool,
    pub unknown: Unknown,
}
impl Message for AnnouncementPromptsState {
    fn write(&self, to: &mut Writer) {
        to.implicit(1, &self.hide_publish_nudge);
        to.unknown(&self.unknown);
    }
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool> {
        match number {
            1 => self.hide_publish_nudge = from.scalar()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn unknown(&self) -> &Unknown {
        &self.unknown
    }
    fn unknown_mut(&mut self) -> &mut Unknown {
        &mut self.unknown
    }
}

/// Number and name of every field, as the source has them.
pub const FIELDS: &[(u32, &str)] = &[
    (1, "accessibility"),
    (2, "accessibilityOverrides"),
    (3, "textualPreview"),
    (20, "emojiPicker"),
    (21, "stickerPicker"),
    (22, "memesPicker"),
    (23, "emoji"),
    (24, "emojiStickerLayout"),
    (25, "favoriteGifs"),
    (40, "favorites"),
    (41, "recentMentions"),
    (42, "sidebar"),
    (43, "memberList"),
    (44, "unreadChannels"),
    (45, "mentionFrecency"),
    (60, "nagbars"),
    (61, "dismissedUpsells"),
    (62, "guildNsfwAgreements"),
    (63, "whatsNew"),
    (80, "privacy"),
    (81, "localSpamOverrides"),
    (82, "sanitizeUrls"),
    (100, "sound"),
    (101, "spellcheck"),
    (102, "searchEngines"),
    (103, "permissionLayout"),
    (104, "guildMemberLayout"),
    (105, "guildFolders"),
    (106, "hiddenGuildButtons"),
    (107, "keyboardModeIntro"),
    (108, "inputMonitoring"),
    (109, "voicePrompts"),
    (110, "sudoPrompt"),
    (111, "keybinds"),
    (112, "chatInput"),
    (113, "saveCameraUploadsToDevice"),
    (114, "doubleTapReaction"),
    (115, "channelFrecency"),
    (116, "announcementPrompts"),
    (117, "doubleTapAction"),
    (118, "swipeRightToLeftAction"),
];

/// The fields that a store can live in.
pub mod field {
    use super::*;
    pub const ACCESSIBILITY: Field<AccessibilitySettings> =
        Field { number: 1, name: "accessibility", get: |all| all.accessibility.clone(), set: |all, value| all.accessibility = Some(value) };
    pub const ACCESSIBILITY_OVERRIDES: Field<AccessibilityOverrides> =
        Field { number: 2, name: "accessibilityOverrides", get: |all| all.accessibility_overrides.clone(), set: |all, value| all.accessibility_overrides = Some(value) };
    pub const TEXTUAL_PREVIEW: Field<TextualPreviewSettings> =
        Field { number: 3, name: "textualPreview", get: |all| all.textual_preview.clone(), set: |all, value| all.textual_preview = Some(value) };
    pub const EMOJI_PICKER: Field<EmojiPickerState> =
        Field { number: 20, name: "emojiPicker", get: |all| all.emoji_picker.clone(), set: |all, value| all.emoji_picker = Some(value) };
    pub const STICKER_PICKER: Field<StickerPickerState> =
        Field { number: 21, name: "stickerPicker", get: |all| all.sticker_picker.clone(), set: |all, value| all.sticker_picker = Some(value) };
    pub const MEMES_PICKER: Field<MemesPickerState> =
        Field { number: 22, name: "memesPicker", get: |all| all.memes_picker.clone(), set: |all, value| all.memes_picker = Some(value) };
    pub const EMOJI: Field<EmojiState> =
        Field { number: 23, name: "emoji", get: |all| all.emoji.clone(), set: |all, value| all.emoji = Some(value) };
    pub const EMOJI_STICKER_LAYOUT: Field<EmojiStickerLayoutSettings> =
        Field { number: 24, name: "emojiStickerLayout", get: |all| all.emoji_sticker_layout.clone(), set: |all, value| all.emoji_sticker_layout = Some(value) };
    pub const FAVORITE_GIFS: Field<FavoriteGifSettings> =
        Field { number: 25, name: "favoriteGifs", get: |all| all.favorite_gifs.clone(), set: |all, value| all.favorite_gifs = Some(value) };
    pub const FAVORITES: Field<FavoritesState> =
        Field { number: 40, name: "favorites", get: |all| all.favorites.clone(), set: |all, value| all.favorites = Some(value) };
    pub const RECENT_MENTIONS: Field<RecentMentionsSettings> =
        Field { number: 41, name: "recentMentions", get: |all| all.recent_mentions.clone(), set: |all, value| all.recent_mentions = Some(value) };
    pub const SIDEBAR: Field<SidebarPreferences> =
        Field { number: 42, name: "sidebar", get: |all| all.sidebar.clone(), set: |all, value| all.sidebar = Some(value) };
    pub const MEMBER_LIST: Field<MemberListState> =
        Field { number: 43, name: "memberList", get: |all| all.member_list.clone(), set: |all, value| all.member_list = Some(value) };
    pub const UNREAD_CHANNELS: Field<UnreadChannelsState> =
        Field { number: 44, name: "unreadChannels", get: |all| all.unread_channels.clone(), set: |all, value| all.unread_channels = Some(value) };
    pub const MENTION_FRECENCY: Field<MentionFrecencyState> =
        Field { number: 45, name: "mentionFrecency", get: |all| all.mention_frecency.clone(), set: |all, value| all.mention_frecency = Some(value) };
    pub const NAGBARS: Field<NagbarDismissals> =
        Field { number: 60, name: "nagbars", get: |all| all.nagbars.clone(), set: |all, value| all.nagbars = Some(value) };
    pub const DISMISSED_UPSELLS: Field<DismissedUpsells> =
        Field { number: 61, name: "dismissedUpsells", get: |all| all.dismissed_upsells.clone(), set: |all, value| all.dismissed_upsells = Some(value) };
    pub const GUILD_NSFW_AGREEMENTS: Field<GuildNsfwAgreements> =
        Field { number: 62, name: "guildNsfwAgreements", get: |all| all.guild_nsfw_agreements.clone(), set: |all, value| all.guild_nsfw_agreements = Some(value) };
    pub const WHATS_NEW: Field<WhatsNewState> =
        Field { number: 63, name: "whatsNew", get: |all| all.whats_new.clone(), set: |all, value| all.whats_new = Some(value) };
    pub const PRIVACY: Field<PrivacyPreferences> =
        Field { number: 80, name: "privacy", get: |all| all.privacy.clone(), set: |all, value| all.privacy = Some(value) };
    pub const LOCAL_SPAM_OVERRIDES: Field<LocalUserSpamOverrides> =
        Field { number: 81, name: "localSpamOverrides", get: |all| all.local_spam_overrides.clone(), set: |all, value| all.local_spam_overrides = Some(value) };
    pub const SOUND: Field<SoundSettings> =
        Field { number: 100, name: "sound", get: |all| all.sound.clone(), set: |all, value| all.sound = Some(value) };
    pub const SPELLCHECK: Field<SpellcheckSettings> =
        Field { number: 101, name: "spellcheck", get: |all| all.spellcheck.clone(), set: |all, value| all.spellcheck = Some(value) };
    pub const SEARCH_ENGINES: Field<SearchEngineSettings> =
        Field { number: 102, name: "searchEngines", get: |all| all.search_engines.clone(), set: |all, value| all.search_engines = Some(value) };
    pub const PERMISSION_LAYOUT: Field<PermissionLayoutSettings> =
        Field { number: 103, name: "permissionLayout", get: |all| all.permission_layout.clone(), set: |all, value| all.permission_layout = Some(value) };
    pub const GUILD_MEMBER_LAYOUT: Field<GuildMemberLayoutSettings> =
        Field { number: 104, name: "guildMemberLayout", get: |all| all.guild_member_layout.clone(), set: |all, value| all.guild_member_layout = Some(value) };
    pub const GUILD_FOLDERS: Field<GuildFolderExpandedState> =
        Field { number: 105, name: "guildFolders", get: |all| all.guild_folders.clone(), set: |all, value| all.guild_folders = Some(value) };
    pub const HIDDEN_GUILD_BUTTONS: Field<HiddenGuildListButtons> =
        Field { number: 106, name: "hiddenGuildButtons", get: |all| all.hidden_guild_buttons.clone(), set: |all, value| all.hidden_guild_buttons = Some(value) };
    pub const KEYBOARD_MODE_INTRO: Field<KeyboardModeIntroState> =
        Field { number: 107, name: "keyboardModeIntro", get: |all| all.keyboard_mode_intro.clone(), set: |all, value| all.keyboard_mode_intro = Some(value) };
    pub const INPUT_MONITORING: Field<InputMonitoringPromptsState> =
        Field { number: 108, name: "inputMonitoring", get: |all| all.input_monitoring.clone(), set: |all, value| all.input_monitoring = Some(value) };
    pub const VOICE_PROMPTS: Field<VoicePromptsState> =
        Field { number: 109, name: "voicePrompts", get: |all| all.voice_prompts.clone(), set: |all, value| all.voice_prompts = Some(value) };
    pub const SUDO_PROMPT: Field<SudoPromptState> =
        Field { number: 110, name: "sudoPrompt", get: |all| all.sudo_prompt.clone(), set: |all, value| all.sudo_prompt = Some(value) };
    pub const KEYBINDS: Field<KeybindSettings> =
        Field { number: 111, name: "keybinds", get: |all| all.keybinds.clone(), set: |all, value| all.keybinds = Some(value) };
    pub const CHAT_INPUT: Field<ChatInputSettings> =
        Field { number: 112, name: "chatInput", get: |all| all.chat_input.clone(), set: |all, value| all.chat_input = Some(value) };
    pub const DOUBLE_TAP_REACTION: Field<ReactionEmoji> =
        Field { number: 114, name: "doubleTapReaction", get: |all| all.double_tap_reaction.clone(), set: |all, value| all.double_tap_reaction = Some(value) };
    pub const CHANNEL_FRECENCY: Field<ChannelFrecencyState> =
        Field { number: 115, name: "channelFrecency", get: |all| all.channel_frecency.clone(), set: |all, value| all.channel_frecency = Some(value) };
    pub const ANNOUNCEMENT_PROMPTS: Field<AnnouncementPromptsState> =
        Field { number: 116, name: "announcementPrompts", get: |all| all.announcement_prompts.clone(), set: |all, value| all.announcement_prompts = Some(value) };
}
