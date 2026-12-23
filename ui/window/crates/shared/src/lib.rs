// SPDX-License-Identifier: AGPL-3.0-or-later

//! What several areas use and what needs both the stores and the controls: hooks of `features/app/hooks`, small rows.

pub mod base_change_nickname_modal;
pub mod channel_chat_layout;
pub mod channel_header_icon;
pub mod channel_view_scaffold;
pub mod avatar;
pub mod avatar_stack;
pub mod avatar_with_presence;
pub mod confirm_modal;
pub mod controls;
pub mod direct_selection_origin;
mod external_link;
pub mod dnd_types;
pub mod expressions;
pub use markdown::guild_acronym;
pub mod form_work;
pub mod gif_indicator;
pub mod guild_banner_collapse;
pub mod messaging;
pub mod native_drag_region;
pub mod guild_icon;
pub mod live_badge;
pub mod keybind_sections;
pub mod mention_badge;
pub mod permission_components;
pub mod recipient_list;
pub mod role_icon;
pub mod spoiler_overlay;
pub mod timestamp_with_tooltip;
pub mod top_nagbar_context;
pub mod typing;
pub mod use_animated_image_url;
pub mod use_animated_media_playback;
pub mod use_channel_hover_preload;
pub mod use_context_menu_hover_state;
pub mod use_guild_banner_presentation;
pub mod use_hover;
pub mod use_save_data;
pub mod use_should_animate;
pub mod use_sticker_animation;
pub mod use_text_overflow;
pub mod user_identity_row;
pub mod user_tag;

pub use channel_chat_layout::ChannelChatLayout;
pub use channel_header_icon::ChannelHeaderIcon;
pub use channel_view_scaffold::ChannelViewScaffold;
pub use native_drag_region::NativeDragRegion;
pub use external_link::{open_external_url, ExternalLink};
