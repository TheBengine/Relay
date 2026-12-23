// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/AdvancedSettingDirectControls.tsx
// and fluxer_app/src/features/user/components/modals/tabs/advanced_settings_tab/AdvancedAccessibilityControls.tsx
// and fluxer_app/src/features/user/components/modals/tabs/advanced_settings_tab/AdvancedAppearanceControls.tsx
// and fluxer_app/src/features/user/components/modals/tabs/advanced_settings_tab/AdvancedChatControls.tsx
// and fluxer_app/src/features/user/components/modals/tabs/advanced_settings_tab/AdvancedClientDeveloperControls.tsx
// and fluxer_app/src/features/user/components/modals/tabs/advanced_settings_tab/AdvancedExperimentalControls.tsx

//! Only what Relay's list of settings holds: not Electron's own settings, premium, the help and download buttons, the
//! voice page's (Relay's voice settings are pages of their own).

use super::configure::{configure_button, Configure};
use crate::chat::{ConvertEmoticonsControl, KeepAttachmentsOnEmptyEditControl, StripTrackingParametersControl, TrustAllExternalLinksControl};
use crate::{said, set, set_user};
use base::{tr, wire};
use shared::confirm_modal::{ConfirmModal, Work};
use state::expressions::favorite_gif::favorite_gif;
use state::notification::inbox::inbox;
use state::search::url_template_providers::SearchProviderMode;
use state::user::privacy_preferences::privacy_preferences;
use state::user::settings_utils::settings_search_index::SearchableSettingItem;
use state::user::user_guild_settings_commands::update_guild_settings;
use state::{advanced_settings, guilds, user_settings};
use ui::commands::modal_commands;
use ui::components::form::Switch;
use ui::components::switch_group::{SwitchGroup, SwitchGroupItem};
use ui_base::accessibility::accessibility;
use ui_base::theme::windows_font;
use view::prelude::*;

pub enum Control {
    Switch(Node),
    Button(Node),
    FullWidth(Node),
}

fn switch(name: impl Into<Str>, flx: &str, value: bool, change: impl Fn(bool) + 'static) -> Control {
    Control::Switch(jsx! {
        <Switch ariaLabel={name.into()} value={value} onChange={change} compact data-flx={format!("user.advanced-settings-tab.switch.{flx}")} />
    })
}

pub fn advanced_setting_control(item: &SearchableSettingItem) -> Option<Control> {
    let on = accessibility();
    let name = item.label;
    let configure = |what| Control::Button(configure_button(what, name));
    Some(match &*item.id {
        "advanced-windows-fluxer-sans" => {
            switch(name, "windows-fluxer-sans", windows_font().use_fluxer_sans(), |on| windows_font().set_use_fluxer_sans(on))
        }
        "accessibility-text-selection" => switch(name, "text-selection", on.enable_text_selection(), |on| set!(enable_text_selection: on)),
        "accessibility-video-seek-thumbnails" => {
            switch(name, "video-seek-thumbnails", on.show_video_seek_preview_thumbnails(), |on| set!(show_video_seek_preview_thumbnails: on))
        }
        "accessibility-stay-interactive-unfocused" => {
            switch(name, "stay-interactive-unfocused", on.stay_interactive_when_unfocused(), |on| set!(stay_interactive_when_unfocused: on))
        }
        "appearance-show-neko" => switch(name, "show-neko", on.show_neko(), |on| set!(show_neko: on)),
        "appearance-keep-neko-still" => switch(name, "keep-neko-still", on.keep_neko_still(), |on| set!(keep_neko_still: on)),
        "appearance-hide-keyboard-hints" => {
            switch(name, "hide-keyboard-hints", !on.hide_keyboard_hints(), |on| set!(hide_keyboard_hints: !on))
        }
        "appearance-enable-favorites" => switch(name, "favorites", on.show_favorites(), |on| set!(show_favorites: on)),
        "appearance-voice-channel-join-behavior" => Control::FullWidth(voice_channel_join_behavior()),
        "chat-settings-auto-send-gifs" => switch(name, "auto-send-gifs", on.auto_send_klipy_gifs(), |on| set!(auto_send_klipy_gifs: on)),
        "chat-settings-save-gif-favorites" => {
            let saved = favorite_gif().save_gif_favorites_as_saved_media();
            switch(name, "save-gif-favorites", saved, |on| favorite_gif().set_save_gif_favorites_as_saved_media(on))
        }
        "chat-settings-message-action-bar" => configure(Configure::MessageActionBar),
        "chat-settings-media-buttons" => configure(Configure::MediaButtons),
        "chat-settings-expression-autocomplete" => configure(Configure::ExpressionAutocomplete),
        "chat-settings-input-buttons" => configure(Configure::InputButtons),
        "chat-settings-search-engines" => configure(Configure::Providers(SearchProviderMode::Text)),
        "chat-settings-translators" => configure(Configure::Providers(SearchProviderMode::Translate)),
        "chat-settings-reverse-image-search" => configure(Configure::Providers(SearchProviderMode::Image)),
        "chat-settings-strip-tracking" => Control::Switch(jsx! { <StripTrackingParametersControl /> }),
        "chat-settings-trust-domains" => Control::Switch(jsx! { <TrustAllExternalLinksControl /> }),
        "chat-settings-convert-emoticons" => Control::Switch(jsx! { <ConvertEmoticonsControl compact /> }),
        "chat-settings-keep-attachments-on-empty-edit" => Control::Switch(jsx! { <KeepAttachmentsOnEmptyEditControl /> }),
        "chat-settings-preupload-attachments" => {
            let early = privacy_preferences().get_preupload_message_attachments();
            switch(name, "preupload-message-attachments", early, |on| privacy_preferences().set_preupload_message_attachments(on))
        }
        "chat-settings-sequential-file-send" => {
            switch(name, "sequential-file-send", on.sequential_file_send(), |on| set!(sequential_file_send: on))
        }
        "chat-settings-scroll-to-bottom-on-send" => {
            switch(name, "scroll-to-bottom-on-send", on.scroll_to_bottom_on_message_send(), |on| set!(scroll_to_bottom_on_message_send: on))
        }
        "chat-settings-skip-mark-all-as-read-confirmation" => {
            let skip = inbox().skip_mark_all_as_read_confirmation();
            switch(name, "skip-mark-all-as-read-confirmation", skip, |on| inbox().set_skip_mark_all_as_read_confirmation(on))
        }
        "chat-settings-double-click-message-actions" => {
            switch(name, "double-click-message-actions", on.message_double_click_actions(), |on| set!(message_double_click_actions: on))
        }
        "chat-settings-hide-muted-channels" => {
            switch(name, "hide-muted-channels", user_settings().default_hide_muted_channels(), ask_hide_muted_channels)
        }
        "advanced-unread-badge-customization" => {
            let on = advanced_settings().unread_badge_customization_enabled();
            let change = |on| advanced_settings().set_unread_badge_customization_enabled(on);
            switch(tr!("Enable unread badge customisation"), "unread-badge-customization", on, change)
        }
        "advanced-hide-blocked-messages" => {
            let hide = advanced_settings().hide_blocked_messages();
            switch(name, "hide-blocked-messages", hide, |on| advanced_settings().set_hide_blocked_messages(on))
        }
        "client-developer-mode" => {
            switch(tr!("Enable developer mode"), "developer-mode", user_settings().developer_mode(), |on| set_user!(developer_mode: on))
        }
        _ => return None,
    })
}

fn voice_channel_join_behavior() -> Node {
    let double_click = accessibility().voice_channel_join_requires_double_click();
    jsx! {
        <SwitchGroup>
            <SwitchGroupItem label={tr!("Require double-click to join voice channels")} value={double_click}
                onChange={|on: bool| set!(voice_channel_join_requires_double_click: on)} />
            <SwitchGroupItem label={tr!("Confirm before joining voice channels")}
                value={accessibility().confirm_before_joining_voice_channels() && !double_click} disabled={double_click}
                onChange={|on: bool| set!(confirm_before_joining_voice_channels: on)} />
        </SwitchGroup>
    }
}

fn ask_hide_muted_channels(hide: bool) {
    let (title, description, all) = if hide {
        (
            "Hide muted channels by default?",
            "New communities you join will automatically have muted channels hidden. Would you also like to apply this setting to all \
             your existing communities?",
            "Apply to all communities",
        )
    } else {
        (
            "Stop hiding muted channels by default?",
            "New communities you join will no longer have muted channels hidden automatically. Would you also like to show muted \
             channels in all your existing communities?",
            "Show in all communities",
        )
    };
    let everywhere = move |_: bool| -> Option<Work> {
        set_user!(default_hide_muted_channels: hide);
        let updates = wire::UserGuildSettings { hide_muted_channels: wire::Field::Is(hide), ..Default::default() };
        for guild_id in rx::untracked(|| guilds().get_guild_ids()) {
            update_guild_settings(Some(guild_id), &updates, true);
        }
        None
    };
    modal_commands::push(move || jsx! {
        <ConfirmModal title={title} description={said(description)} primaryText={Str::from(all)} secondaryText={tr!("New communities only")}
            onPrimary={everywhere} onSecondary={move |_: bool| set_user!(default_hide_muted_channels: hide)} />
    });
}
