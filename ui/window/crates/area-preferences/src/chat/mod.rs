// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/ChatSettingsTab.tsx and
// chat_settings_tab/{DisplayTab,ChatSettingsTabInputTab,ChatSettingsTabLinksTab}.tsx

use crate::{said, set_user};
use base::constants::user_constants::render_spoilers;
use base::{tr, Permissions};
use css::{DisplayTab as styles, TabInline};
use shared::confirm_modal::ConfirmModal;
use state::messaging::chat_input_settings::chat_input_settings;
use state::permissions::permission_utils::format_permission_label;
use state::trusted_domain::trusted_domain::trusted_domain;
use state::user::user_message_descriptors as texts;
use state::{advanced_settings, user_settings};
use ui::commands::modal_commands;
use ui::components::form::Switch;
use ui::components::switch_group::{SwitchGroup, SwitchGroupItem};
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent, SettingsTabSection};
use ui::radio_group::{RadioGroup, RadioOption};
use ui::ButtonVariant;
use view::prelude::*;

fn spoiler_options() -> Vec<RadioOption> {
    let label = format_permission_label(Permissions::MANAGE_MESSAGES, false);
    vec![
        RadioOption::new(render_spoilers::ON_CLICK.to_string(), tr!("On click")).desc(tr!("Show spoiler content when clicked")),
        RadioOption::new(render_spoilers::IF_MODERATOR.to_string(), tr!("In channels I moderate")).desc(tr!(
            "Always show spoiler content in channels where you have the \"{manageMessagesPermissionLabel}\" permission",
            manageMessagesPermissionLabel = label
        )),
        RadioOption::new(render_spoilers::ALWAYS.to_string(), tr!("Always")).desc(tr!("Always show spoiler content")),
    ]
}

#[component]
fn DisplayTabContent() -> Node {
    let settings = user_settings();
    let content = |number: &str| format!("user.chat-settings-tab.display-tab.display-tab-content.section-content{number}");
    jsx! {
        <>
            <SettingsTabSection title={texts::media_display_descriptor()}>
                <div className={styles::sectionContent} data-flx={content("")}>
                    <SwitchGroup>
                        <SwitchGroupItem label={tr!("When posted as links in chat").into_node()} value={settings.inline_embed_media()}
                            onChange={|on: bool| set_user!(inline_embed_media: on)} />
                        <SwitchGroupItem label={tr!("When uploaded directly to {productName}", productName = "Relay").into_node()}
                            value={settings.inline_attachment_media()} onChange={|on: bool| set_user!(inline_attachment_media: on)} />
                    </SwitchGroup>
                </div>
            </SettingsTabSection>
            <SettingsTabSection title={texts::link_previews_descriptor()}>
                <div className={styles::sectionContent} data-flx={content("--2")}>
                    <Switch label={tr!("Show embeds and preview website links")} value={settings.render_embeds()}
                        onChange={|on: bool| set_user!(render_embeds: on)}
                        data-flx="user.chat-settings-tab.display-tab.display-tab-content.switch.update" />
                </div>
            </SettingsTabSection>
            <SettingsTabSection title={tr!("Reactions")}>
                <div className={styles::sectionContent} data-flx={content("--3")}>
                    <Switch label={tr!("Show emoji reactions on messages")} value={settings.render_reactions()}
                        onChange={|on: bool| set_user!(render_reactions: on)}
                        data-flx="user.chat-settings-tab.display-tab.display-tab-content.switch.update--2" />
                </div>
            </SettingsTabSection>
            <SettingsTabSection title={tr!("Spoiler content")}>
                <div className={styles::radioSection} data-flx="user.chat-settings-tab.display-tab.display-tab-content.radio-section">
                    <RadioGroup options={spoiler_options()} value={Str::from(settings.render_spoilers().to_string())}
                        onChange={|value: Str| {
                            if let Ok(value) = value.parse() {
                                set_user!(render_spoilers: value);
                            }
                        }}
                        aria-label={tr!("Spoiler content")}
                        data-flx="user.chat-settings-tab.display-tab.display-tab-content.radio-group.update" />
                </div>
            </SettingsTabSection>
        </>
    }
}

/// `compact`: in "Advanced", where its row has the label.
#[component]
pub fn ConvertEmoticonsControl(compact: bool) -> Node {
    let label = texts::convert_emoticons_to_emoji_descriptor();
    jsx! {
        <Switch ariaLabel={label.clone()} label={(!compact).then_some(label).into_node()} value={chat_input_settings().convert_emoticons()}
            onChange={|on: bool| chat_input_settings().set_convert_emoticons(on)} compact={compact}
            data-flx="user.chat-settings-tab.input-tab.convert-emoticons-control.switch" />
    }
}

#[component]
pub fn KeepAttachmentsOnEmptyEditControl() -> Node {
    jsx! {
        <Switch ariaLabel={texts::keep_attachments_when_clearing_an_edit_descriptor()}
            value={advanced_settings().keep_attachments_on_empty_message_edit()}
            onChange={|on: bool| advanced_settings().set_keep_attachments_on_empty_message_edit(on)} compact
            data-flx="user.chat-settings-tab.input-tab.keep-attachments-on-empty-edit-control.switch" />
    }
}

#[component]
pub fn TrustAllExternalLinksControl() -> Node {
    let ask = |trust: bool| {
        modal_commands::push(move || {
            let (title, description, text, variant) = if trust {
                (
                    tr!("Trust all external links?"),
                    "This will trust all external links and skip the warning for every domain. Your existing trusted domains will be replaced. This is less secure.",
                    texts::trust_all_descriptor(),
                    ButtonVariant::Danger,
                )
            } else {
                (
                    tr!("Stop trusting all links?"),
                    "External link warnings will be shown again. You will need to add trusted domains individually.",
                    tr!("Disable trust all"),
                    ButtonVariant::Primary,
                )
            };
            let confirm = move |_: bool| -> Option<shared::confirm_modal::Work> {
                Some(Box::pin(async move { trusted_domain().set_trust_all_domains(trust).await.is_ok() }))
            };
            jsx! {
                <ConfirmModal title={title} description={said(description)} primaryText={text} primaryVariant={variant} onPrimary={confirm} />
            }
        });
    };
    jsx! {
        <Switch ariaLabel={texts::trust_all_external_links_descriptor()} value={trusted_domain().trust_all_domains()} onChange={ask} compact
            data-flx="user.chat-settings-tab.links-tab.links-tab-content.switch.trust-all-change" />
    }
}

#[component]
pub fn StripTrackingParametersControl() -> Node {
    jsx! {
        <Switch ariaLabel={texts::strip_tracking_parameters_from_urls_descriptor()} value={user_settings().get_sanitize_urls()}
            onChange={|on: bool| user_settings().set_sanitize_urls(on)} compact
            data-flx="user.chat-settings-tab.links-tab.links-tab-content.switch.sanitize-urls-change" />
    }
}

#[component]
fn ChatSettingsSections() -> Node {
    jsx! {
        <>
            <SettingsSection id="display" title={texts::display_2_descriptor()}><DisplayTabContent /></SettingsSection>
            <SettingsSection id="input" title={texts::input_descriptor()}><ConvertEmoticonsControl /></SettingsSection>
        </>
    }
}

#[component]
pub fn ChatSettingsTab() -> Node {
    jsx! { <SettingsTabContainer><SettingsTabContent><ChatSettingsSections /></SettingsTabContent></SettingsTabContainer> }
}

#[component]
pub fn ChatSettingsInlineContent() -> Node {
    jsx! {
        <div className={TabInline::container} data-flx="user.chat-settings-tab.chat-settings-inline-content.div"><ChatSettingsSections /></div>
    }
}
