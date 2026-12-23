// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/advanced_settings_tab/AdvancedChatControls.tsx

//! The settings behind a "Configure" button: each opens a small window of its own.

use super::search_engines::EngineSections;
use crate::set;
use base::tr;
use icons::{GearIcon, Weight};
use state::search::url_template_providers::SearchProviderMode;
use ui::commands::modal_commands;
use ui::components::switch_group::{SwitchGroup, SwitchGroupItem};
use ui::dialogs::modal;
use ui::{Button, ButtonVariant};
use ui_base::accessibility::accessibility;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Configure {
    MessageActionBar,
    MediaButtons,
    ExpressionAutocomplete,
    InputButtons,
    Providers(SearchProviderMode),
}

impl Configure {
    fn name(self) -> &'static str {
        match self {
            Self::MessageActionBar => "message-action-bar",
            Self::MediaButtons => "media-buttons",
            Self::ExpressionAutocomplete => "expression-autocomplete",
            Self::InputButtons => "input-buttons",
            Self::Providers(SearchProviderMode::Text) => "search-engines",
            Self::Providers(SearchProviderMode::Translate) => "translators",
            Self::Providers(SearchProviderMode::Image) => "reverse-image-search",
        }
    }
}

pub fn configure_button(what: Configure, title: &'static str) -> Node {
    let open = move || {
        modal_commands::push(move || jsx! { <ConfigureModal what={what} title={title} /> });
    };
    let part = if matches!(what, Configure::Providers(_)) { "provider-settings-button" } else { "switch-group-settings-button" };
    let icon = jsx! {
        <GearIcon size={rem_from_px(14.0)} weight={Weight::Bold} data-flx={format!("user.advanced-settings-tab.{part}.gear-icon")} />
    };
    jsx! {
        <Button variant={ButtonVariant::Secondary} compact leftIcon={icon} onClick={open}
            data-flx={format!("user.advanced-settings-tab.{}-control.configure-button", what.name())}>{tr!("Configure")}</Button>
    }
}

#[component]
fn ConfigureModal(what: Configure, title: &'static str) -> Node {
    let part = if matches!(what, Configure::Providers(_)) { "provider-settings-modal" } else { "switch-group-settings-modal" };
    let flx = |name: &str| format!("user.advanced-settings-tab.{part}.{name}");
    let content = match what {
        Configure::MessageActionBar => message_action_bar(),
        Configure::MediaButtons => media_buttons(),
        Configure::ExpressionAutocomplete => expression_autocomplete(),
        Configure::InputButtons => input_buttons(),
        Configure::Providers(kind) => jsx! { <EngineSections kind={kind} /> },
    };
    jsx! {
        <modal::Root onClose={modal_commands::pop} data-flx={flx("modal-root")}>
            <modal::Header title={title} onClose={modal_commands::pop} data-flx={flx("modal-header")} />
            <modal::Content data-flx={flx("modal-content")}>
                <modal::ContentLayout data-flx={flx("modal-content-layout")}>{content}</modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}

fn item(label: Str, value: bool, change: fn(bool)) -> Node {
    jsx! { <SwitchGroupItem label={label} value={value} onChange={change} /> }
}

fn message_action_bar() -> Node {
    let on = accessibility();
    let (is_shown, only_more) = (on.show_message_action_bar(), on.show_message_action_bar_only_more_button());
    jsx! {
        <SwitchGroup>
            {item(tr!("Show message action bar"), is_shown, |on| set!(show_message_action_bar: on))}
            <SwitchGroupItem label={tr!("Show only the more button")} value={only_more} disabled={!is_shown}
                onChange={|on: bool| set!(show_message_action_bar_only_more_button: on)} />
            <SwitchGroupItem label={tr!("Show quick reactions")} value={on.show_message_action_bar_quick_reactions()}
                disabled={!is_shown || only_more} onChange={|on: bool| set!(show_message_action_bar_quick_reactions: on)} />
            <SwitchGroupItem label={tr!("Enable Shift to expand")} value={on.show_message_action_bar_shift_expand()}
                disabled={!is_shown || only_more} onChange={|on: bool| set!(show_message_action_bar_shift_expand: on)} />
        </SwitchGroup>
    }
}

fn media_buttons() -> Node {
    let on = accessibility();
    jsx! {
        <SwitchGroup>
            {item(tr!("Show GIF indicator"), on.show_gif_indicator(), |on| set!(show_gif_indicator: on))}
            {item(tr!("Show attachment expiration indicator"), on.show_attachment_expiry_indicator(), |on| set!(show_attachment_expiry_indicator: on))}
            {item(tr!("Show delete button"), on.show_media_delete_button(), |on| set!(show_media_delete_button: on))}
            {item(tr!("Show download button"), on.show_media_download_button(), |on| set!(show_media_download_button: on))}
            {item(tr!("Show favourite button"), on.show_media_favorite_button(), |on| set!(show_media_favorite_button: on))}
            {item(tr!("Show suppress embeds button"), on.show_suppress_embeds_button(), |on| set!(show_suppress_embeds_button: on))}
        </SwitchGroup>
    }
}

fn expression_autocomplete() -> Node {
    let on = accessibility();
    let defaults = on.show_default_emojis_in_expression_autocomplete();
    let custom = on.show_custom_emojis_in_expression_autocomplete();
    let stickers = on.show_stickers_in_expression_autocomplete();
    let memes = on.show_memes_in_expression_autocomplete();
    jsx! {
        <SwitchGroup>
            {item(tr!("Show default emojis in expression autocomplete"), defaults, |on| set!(show_default_emojis_in_expression_autocomplete: on))}
            {item(tr!("Show custom emojis in expression autocomplete"), custom, |on| set!(show_custom_emojis_in_expression_autocomplete: on))}
            {item(tr!("Show stickers in expression autocomplete"), stickers, |on| set!(show_stickers_in_expression_autocomplete: on))}
            {item(tr!("Show saved media in expression autocomplete"), memes, |on| set!(show_memes_in_expression_autocomplete: on))}
        </SwitchGroup>
    }
}

fn input_buttons() -> Node {
    let on = accessibility();
    jsx! {
        <SwitchGroup>
            {item(tr!("Show GIFs button"), on.show_gif_button(), |on| set!(show_gif_button: on))}
            {item(tr!("Show media button"), on.show_memes_button(), |on| set!(show_memes_button: on))}
            {item(tr!("Show stickers button"), on.show_stickers_button(), |on| set!(show_stickers_button: on))}
            {item(tr!("Show emoji button"), on.show_emoji_button(), |on| set!(show_emoji_button: on))}
            {item(tr!("Show send button"), on.show_message_send_button(), |on| set!(show_message_send_button: on))}
        </SwitchGroup>
    }
}
