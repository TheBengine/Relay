// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/appearance_tab/{InterfaceTab,ChannelListTab,ActiveNowTab,
// AppearanceTabHdrTab,StreamerModeTab,ThemesLinkContent}.tsx

use crate::{said, set};
use base::tr;
use css::{ChannelItemSurface, InterfaceTab as styles, StreamerModeTab as streamer_styles, ThemesLinkContent as link_styles};
use shared::avatars::{AvatarStack, MockAvatar};
use shared::messaging::typing::Typing;
use state::slots::{ChannelItemPreview, CHANNEL_ITEM_PREVIEW, OPEN_USER_SETTINGS};
use state::user::avatar_utils::get_default_avatar_url_for_index;
use state::{privacy_preferences, streamer_mode};
use ui::components::form::Switch;
use ui::dialogs::shared::SettingsTabSection;
use ui::radio_group::{RadioGroup, RadioOption};
use ui::{FocusRing, Tooltip, Trans};
use ui_base::accessibility::{accessibility, ChannelTypingIndicatorMode as Mode, HdrDisplayMode};
use ui_base::focus_ring::Offset;
use view::prelude::*;

#[component]
fn ChannelListPreview(mode: Mode) -> Node {
    let names = || jsx! {
        <span className={styles::tooltipContent} data-flx="user.appearance-tab.interface-tab.channel-list-preview.tooltip-content">
            <Trans>
                <strong data-flx="user.appearance-tab.interface-tab.channel-list-preview.strong">"Kenji"</strong>{", "}
                <strong data-flx="user.appearance-tab.interface-tab.channel-list-preview.strong--2">"Amara"</strong>{" and "}
                <strong data-flx="user.appearance-tab.interface-tab.channel-list-preview.strong--3">"Mateo"</strong>{" are typing..."}
            </Trans>
        </span>
    };
    let avatars = || jsx! {
        <AvatarStack size={12} maxVisible={5} className={styles::typingAvatars}>
            {(1..=3).map(|index| jsx! {
                <MockAvatar key={index} size={12.0} userTag={format!("User {index}")} avatarUrl={get_default_avatar_url_for_index(index)}
                    data-flx="user.appearance-tab.interface-tab.channel-list-preview.mock-avatar" />
            }).collect::<Vec<_>>()}
        </AvatarStack>
    };
    let typing_indicator = (mode != Mode::Hidden).then(|| jsx! {
        <Tooltip text={names}>
            <div className={styles::typingContainer} data-flx="user.appearance-tab.interface-tab.channel-list-preview.typing-container">
                <Typing className={styles::typingAnimationWrapper} size={20.0} color="var(--surface-interactive-selected-color)" />
                {(mode == Mode::Avatars).then(avatars)}
            </div>
        </Tooltip>
    });
    let item = CHANNEL_ITEM_PREVIEW.call(ChannelItemPreview {
        name: "general".into(),
        typing_indicator: typing_indicator.into_node(),
        class_name: cx!["cursor-default", ChannelItemSurface::channelItemSurface],
    });
    jsx! {
        <div className={styles::previewContainer} data-flx="user.appearance-tab.interface-tab.channel-list-preview.preview-container">
            <div className={styles::previewContent} data-flx="user.appearance-tab.interface-tab.channel-list-preview.preview-content">{item}</div>
        </div>
    }
}

#[component]
pub fn InterfaceTabContent() -> Node {
    let mode = accessibility().channel_typing_indicator_mode();
    let modes = [Mode::Avatars, Mode::IndicatorOnly, Mode::Hidden];
    let options = vec![
        RadioOption::new("0", tr!("Typing indicator + avatars")).desc(tr!("Show typing indicator with user avatars in the channel list")),
        RadioOption::new("1", tr!("Typing indicator only")).desc(tr!("Show just the typing indicator without avatars")),
        RadioOption::new("2", tr!("Hidden")).desc(tr!("Don't show typing indicators in the channel list")),
    ];
    let change = move |value: Str| {
        if let Some(mode) = value.parse::<usize>().ok().and_then(|index| modes.get(index)) {
            set!(channel_typing_indicator_mode: *mode);
        }
    };
    jsx! {
        <SettingsTabSection title={tr!("Channel list typing indicators")}>
            <ChannelListPreview mode={mode} />
            <RadioGroup options={options} value={Str::from((mode as u32).to_string())} onChange={change}
                aria-label={tr!("Channel list typing indicator mode")}
                data-flx="user.appearance-tab.interface-tab.interface-tab-content.radio-group.update" />
        </SettingsTabSection>
    }
}

#[component]
pub fn ChannelListTabContent() -> Node {
    jsx! {
        <Switch label={tr!("Show unread indicator on muted channels")} value={accessibility().show_faded_unread_on_muted_channels()}
            onChange={|value: bool| set!(show_faded_unread_on_muted_channels: value)}
            data-flx="user.appearance-tab.channel-list-tab.channel-list-tab-content.switch.update" />
    }
}

#[component]
pub fn ActiveNowTabContent() -> Node {
    let description = "Show active now on the home screen to surface friends active in voice. You'll see a preview, the channel context, who's already there, and a quick way to join in.";
    jsx! {
        <Switch label={said("Show active now on the home screen")} description={said(description)} value={privacy_preferences().get_show_active_now()}
            onChange={|value: bool| privacy_preferences().set_show_active_now(value)}
            data-flx="user.appearance-tab.active-now-tab.active-now-tab-content.switch.toggle" />
    }
}

#[component]
pub fn HdrTabContent() -> Node {
    let options = vec![
        RadioOption::new("full", tr!("Full dynamic range")).desc(tr!("Display HDR images at full brightness and colour range.")),
        RadioOption::new("standard", tr!("Standard range")).desc(tr!("Tone-map HDR images to standard range, reducing peak brightness.")),
    ];
    let mode = if accessibility().hdr_display_mode() == HdrDisplayMode::Full { "full" } else { "standard" };
    let change = |value: Str| set!(hdr_display_mode: if &*value == "full" { HdrDisplayMode::Full } else { HdrDisplayMode::Standard });
    jsx! {
        <RadioGroup options={options} value={Str::Static(mode)} onChange={change} aria-label={tr!("High dynamic range display mode")}
            data-flx="user.appearance-tab.hdr-tab.hdr-tab-content.radio-group.update" />
    }
}

#[component]
pub fn StreamerModeTabContent() -> Node {
    let mode = streamer_mode();
    jsx! {
        <div className={streamer_styles::container} data-flx="user.appearance-tab.streamer-mode-tab.container">
            <Switch label={tr!("Turn on streaming privacy")} description={tr!("Mask private details before sharing your screen or stream.")}
                value={mode.manual_enabled()} onChange={|on: bool| streamer_mode().set_manual_enabled(on)}
                data-flx="user.appearance-tab.streamer-mode-tab.streamer-mode-tab-content.switch.set-manual-enabled" />
            <Switch label={tr!("Turn on automatically when OBS or XSplit is detected")} value={mode.auto_enable()}
                onChange={|on: bool| streamer_mode().set_auto_enable(on)}
                data-flx="user.appearance-tab.streamer-mode-tab.streamer-mode-tab-content.switch.set-auto-enable" />
            <fieldset className={streamer_styles::behaviorGroup} data-flx="user.appearance-tab.streamer-mode-tab.behavior-group">
                <legend className={streamer_styles::behaviorLegend} data-flx="user.appearance-tab.streamer-mode-tab.behavior-legend">
                    {tr!("When streaming privacy is on")}
                </legend>
                <div className={streamer_styles::behaviorStack} data-flx="user.appearance-tab.streamer-mode-tab.behavior-stack">
                    <Switch label={tr!("Mask private account details like email, linked accounts, and notes")} value={mode.hide_personal_information()}
                        onChange={|on: bool| streamer_mode().set_hide_personal_information(on)}
                        data-flx="user.appearance-tab.streamer-mode-tab.streamer-mode-tab-content.switch.set-hide-personal-information" />
                    <Switch label={tr!("Mask community invite links")} value={mode.hide_invite_links()}
                        onChange={|on: bool| streamer_mode().set_hide_invite_links(on)}
                        data-flx="user.appearance-tab.streamer-mode-tab.streamer-mode-tab-content.switch.set-hide-invite-links" />
                    <Switch label={tr!("Mute app sound effects")} value={mode.disable_sounds()}
                        onChange={|on: bool| streamer_mode().set_disable_sounds(on)}
                        data-flx="user.appearance-tab.streamer-mode-tab.streamer-mode-tab-content.switch.set-disable-sounds" />
                    <Switch label={tr!("Pause notifications")} value={mode.disable_notifications()}
                        onChange={|on: bool| streamer_mode().set_disable_notifications(on)}
                        data-flx="user.appearance-tab.streamer-mode-tab.streamer-mode-tab-content.switch.set-disable-notifications" />
                </div>
            </fieldset>
        </div>
    }
}

#[component]
pub fn ThemesLinkContent() -> Node {
    jsx! {
        <p className={link_styles::text} data-flx="user.appearance-tab.themes-link-content.text">
            <>
                <Trans>{"You can pick a dark or light theme and change colours and quick CSS in "}</Trans>
                <FocusRing offset={Offset::all(-2.0)}>
                    <button type="button" className={link_styles::link} onClick={|| OPEN_USER_SETTINGS.call(Some("themes"))}
                        data-flx="user.appearance-tab.themes-link-content.link.open-themes-tab.button">
                        {"\"Themes\""}
                    </button>
                </FocusRing>
                <Trans>{"."}</Trans>
            </>
        </p>
    }
}
