// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{VoiceConnectionStatus.tsx,voice_connection_status/VoiceConnectionStatusInner.tsx,
// voice_connection_status/AudioProcessingButton.tsx}

use super::local_participant_controls::LocalParticipantControls;
use super::voice_details_popout::VoiceDetailsPopout;
use super::voice_participant_avatar_entries::use_voice_participant_avatar_entries;
use super::voice_participant_avatar_stack::VoiceParticipantSpeakingAvatarStack;
use crate::engine::connection::{connection, DisconnectReason};
use crate::engine::media_engine::media_engine;
use crate::relay::call_state::{relay_call_state, RelaySound};
use crate::relay::connection_line::RelayConnectionLine;
use crate::state::voice_settings::{voice_settings, ViewSetting};
use base::{tr, Id};
use css::VoiceConnectionStatus as styles;
use icons::{ArrowClockwiseIcon, PhoneXIcon, WaveformIcon, Weight, XIcon};
use router::Link;
use rx::untracked;
use std::rc::Rc;
use ::state::channel::channel_utils::{get_dm_display_name, get_name};
use ::state::navigation::routes;
use ::state::{channels, guilds, slots, Channel, Guild};
use ui::action_menu::{CheckboxItem, MenuGroup};
use ui::commands::context_menu_commands::open_from_event;
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{Popout, PopoutRender};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// A small round button of the panel, with its name as a tooltip.
fn control_button(label: Str, selected: Option<bool>, on_click: impl Fn() + 'static, data_flx: &'static str, icon: Node) -> Node {
    jsx! {
        <Tooltip text={&label}>
            <FocusRing offset={-2}>
                <button type="button" className={cx![styles::controlButton, (selected == Some(true)).then_some(styles::selected)]}
                    onClick={move |_: MouseEvent| on_click()} aria-label={&label}
                    aria-pressed={selected.map(|selected| if selected { "true" } else { "false" })} data-flx={data_flx}>
                    {icon}
                </button>
            </FocusRing>
        </Tooltip>
    }
}

fn open_status_menu(event: MouseEvent) {
    let shown = untracked(|| voice_settings().is(ViewSetting::ShowVoiceConnectionAvatarStack));
    let menu = move |on_close: Callback| {
        let change = move |checked: bool| {
            voice_settings().set(ViewSetting::ShowVoiceConnectionAvatarStack, checked);
            on_close.run();
        };
        jsx! {
            <MenuGroup data-flx="voice.voice-connection-status.handle-voice-connection-status-context-menu.menu-group">
                <CheckboxItem checked={shown} onCheckedChange={change}
                    data-flx="voice.voice-connection-status.handle-voice-connection-status-context-menu.checkbox-item">
                    {tr!("Show call avatars")}
                </CheckboxItem>
            </MenuGroup>
        }
    };
    open_from_event(&event, menu, Default::default());
}

#[component]
fn ResolvedVoiceConnectionStatusInner(channel: Rc<Channel>, guild: Option<Rc<Guild>>) -> Node {
    let call = connection().state();
    let sound = relay_call_state().sound();
    let entries = use_voice_participant_avatar_entries(call.guild, Some(channel.id));
    let status = if sound == RelaySound::Reconnecting {
        tr!("Reconnecting...")
    } else if call.connecting || sound != RelaySound::Up {
        tr!("Connecting...")
    } else if call.connected {
        tr!("In voice chat")
    } else {
        tr!("Disconnected")
    };
    let status_class = if call.connecting || sound != RelaySound::Up {
        styles::statusConnecting
    } else if call.connected {
        styles::statusConnected
    } else {
        styles::statusDisconnected
    };
    let shows_avatars = call.connected && voice_settings().is(ViewSetting::ShowVoiceConnectionAvatarStack) && !entries.is_empty();
    let is_private = channel.is_private();
    let route = match &guild {
        _ if is_private => routes::dm_channel(channel.id),
        Some(guild) => routes::guild_channel(guild.id, Some(channel.id)),
        None => return Node::Empty,
    };
    let avatar_guild: Option<Id> = guild.as_ref().map(|guild| guild.id).or(channel.guild_id);
    let name: Str = if is_private {
        get_dm_display_name(&channel)
    } else {
        let own = channel.name.as_deref().map(str::trim).filter(|name| !name.is_empty()).map(|name| name.to_owned().into());
        own.unwrap_or_else(|| get_name(&channel))
    };
    let guild_name = guild.as_ref().map(|guild| guild.name.clone()).unwrap_or_default();
    let source_label = if is_private { name.clone() } else { format!("{name} / {guild_name}").into() };
    let details = |popout: PopoutRender| jsx! { <VoiceDetailsPopout onClose={popout.on_close} /> };
    jsx! {
        <div className={styles::voiceConnectionContainer}
            data-flx="voice.voice-connection-status.voice-connection-status-inner.voice-connection-container">
            <div className={styles::statusRow} data-flx="voice.voice-connection-status.voice-connection-status-inner.status-row">
                <RelayConnectionLine />
                <Popout uniqueId="voice-details-popout" position={Placement::TOP} offsetMainAxis={16.0} render={details}>
                    <FocusRing offset={-2} data-flx="voice.voice-connection-status.voice-connection-status-inner.focus-ring-wrapper">
                        <button type="button" className={cx![styles::statusButton, status_class]} onContextMenu={open_status_menu}
                            data-flx="voice.voice-connection-status.voice-connection-status-inner.focus-ring-wrapper">
                            {status}
                        </button>
                    </FocusRing>
                </Popout>
                <div className={styles::controls} data-flx="voice.voice-connection-status.voice-connection-status-inner.controls">
                    <span className={styles::controlSlot}
                        data-flx="voice.voice-connection-status.voice-connection-status-inner.resolved-voice-connection-status-inner.control-slot">
                        // Relay's own chain of filters works on every call, so the button opens Relay's settings of it.
                        {control_button(tr!("Audio processing (focused voice)"), Some(true), || slots::OPEN_USER_SETTINGS.call(Some("voice_video")),
                            "voice.voice-connection-status.audio-processing-button.control-button.click", jsx! {
                            <WaveformIcon weight={Weight::Bold} className={styles::icon}
                                data-flx="voice.voice-connection-status.audio-processing-button.icon" />
                        })}
                    </span>
                    {control_button(tr!("Disconnect"), None, || media_engine().disconnect_from_voice_channel(DisconnectReason::User),
                        "voice.voice-connection-status.voice-connection-status-inner.control-button", jsx! {
                        <PhoneXIcon weight={Weight::Fill} className={styles::icon}
                            data-flx="voice.voice-connection-status.voice-connection-status-inner.icon" />
                    })}
                </div>
            </div>
            <div className={styles::connectionInfo} data-flx="voice.voice-connection-status.voice-connection-status-inner.connection-info">
                <div className={styles::channelSourceRow} data-flx="voice.voice-connection-status.voice-connection-status-inner.channel-source-row">
                    <FocusRing offset={-2} data-flx="voice.voice-connection-status.voice-connection-status-inner.focus-ring--2">
                        <Link to={route} className={styles::channelSourceLink} aria-label={tr!("Jump to {channelSourceLabel}", channelSourceLabel = source_label)}
                            onContextMenu={open_status_menu}
                            data-flx="voice.voice-connection-status.voice-connection-status-inner.channel-source-link.voice-connection-status-context-menu">
                            {if is_private {
                                jsx! {
                                    <span className={styles::channelSourceText}
                                        data-flx="voice.voice-connection-status.voice-connection-status-inner.channel-source-text">{name}</span>
                                }
                            } else {
                                jsx! {
                                    <span className={styles::channelSourceText}
                                        data-flx="voice.voice-connection-status.voice-connection-status-inner.channel-source-text--2">
                                        <span className={styles::channelSourceChannel}
                                            data-flx="voice.voice-connection-status.voice-connection-status-inner.channel-source-channel">{name}</span>
                                        <span className={styles::channelSourceSeparator}
                                            data-flx="voice.voice-connection-status.voice-connection-status-inner.channel-source-separator">" / "</span>
                                        <span className={styles::channelSourceGuild}
                                            data-flx="voice.voice-connection-status.voice-connection-status-inner.channel-source-guild">{guild_name}</span>
                                    </span>
                                }
                            }}
                        </Link>
                    </FocusRing>
                </div>
                {shows_avatars.then(|| jsx! {
                    <div className={styles::channelAvatarStack}
                        data-flx="voice.voice-connection-status.voice-connection-status-inner.channel-avatar-stack">
                        <VoiceParticipantSpeakingAvatarStack entries={entries} guild={avatar_guild} channel={channel.id} size={32} maxVisible={4}
                            deduplicateUsers={true} />
                    </div>
                })}
            </div>
            <div className={styles::mediaSection} data-flx="voice.voice-connection-status.voice-connection-status-inner.media-section">
                <LocalParticipantControls />
            </div>
        </div>
    }
}

#[component]
fn FailedVoiceConnectionStatus() -> Node {
    let retry = || media_engine().retry_failed_voice_connection();
    jsx! {
        <div className={styles::voiceConnectionContainer}
            data-flx="voice.voice-connection-status.failed-voice-connection-status.voice-connection-container">
            <div className={styles::statusRow} data-flx="voice.voice-connection-status.failed-voice-connection-status.status-row">
                <button type="button" className={cx![styles::statusButton, styles::statusDisconnected]} onClick={move |_: MouseEvent| retry()}
                    data-flx="voice.voice-connection-status.failed-voice-connection-status.status-button">
                    {tr!("Connection failed")}
                </button>
                <div className={styles::controls} data-flx="voice.voice-connection-status.failed-voice-connection-status.controls">
                    {control_button(tr!("Try again"), None, retry,
                        "voice.voice-connection-status.failed-voice-connection-status.retry-button", jsx! {
                        <ArrowClockwiseIcon weight={Weight::Bold} className={styles::icon}
                            data-flx="voice.voice-connection-status.failed-voice-connection-status.retry-icon" />
                    })}
                    {control_button(tr!("Dismiss"), None, || media_engine().dismiss_failed_voice_connection(),
                        "voice.voice-connection-status.failed-voice-connection-status.dismiss-button", jsx! {
                        <XIcon weight={Weight::Bold} className={styles::icon}
                            data-flx="voice.voice-connection-status.failed-voice-connection-status.dismiss-icon" />
                    })}
                </div>
            </div>
        </div>
    }
}

/// The call this window is in, above the user area.
#[component]
pub fn VoiceConnectionStatus() -> Node {
    let call = connection().state();
    let Some(channel) = call.channel else { return Node::Empty };
    if call.failed.is_some() {
        return jsx! { <FailedVoiceConnectionStatus /> };
    }
    let Some(channel) = channels().get_channel(channel) else { return Node::Empty };
    let guild = call.guild.and_then(|guild| guilds().get_guild(guild));
    if !channel.is_private() && guild.is_none() {
        return Node::Empty;
    }
    jsx! { <ResolvedVoiceConnectionStatusInner channel={channel} guild={guild} /> }
}
