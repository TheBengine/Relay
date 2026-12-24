// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/profile/VoiceActivityCard.tsx

use base::constants::channel_constants::channel_types;
use base::{tr, Id};
use css::{LiveBadge as live, VoiceActivityCard as styles};
use icons::{CaretRightIcon, PhoneIcon};
use shared::avatars::Avatar;
use shared::avatars::AvatarStack;
use shared::controls::group_dm_avatar;
use shared::avatars::GuildIcon;
use state::channel::channel_utils::get_dm_display_name;
use state::navigation::navigation_commands;
use state::slots::{self, ChannelIcon, StreamWatch, StreamWatchAsked, VoiceActivity, VoiceJoinAsked};
use state::user::nickname_utils::{get_nickname, NameScope};
use state::voice::voice_participant_sort_utils::{sort_voice_participant_items_with_snapshot, VoiceParticipantSortSnapshot};
use state::{channels, guilds, users, User};
use std::rc::Rc;
use ui::button::Button;
use ui::components::spinner::{Spinner, SpinnerSize};
use ui::{Tooltip, TooltipMaxWidth, Trans};
use view::prelude::*;

fn channel_icon(kind: u32, class_name: &'static str, data_flx: &'static str) -> Node {
    if !slots::CHANNEL_ICON.is_filled() {
        return Node::Empty;
    }
    slots::CHANNEL_ICON.call(ChannelIcon { channel: None, kind, class_name: class_name.into(), data_flx: data_flx.into(), size: None })
}

fn go_to(guild: Option<Id>, channel: Id) {
    navigation_commands::select_channel(guild, Some(channel), None, Default::default());
}

/// Whoever the call belongs to, and everybody else in it, as the call lists them.
fn use_people(activity: &VoiceActivity) -> Vec<Rc<User>> {
    let snapshot = use_ref(VoiceParticipantSortSnapshot::default);
    let mut people: Vec<Rc<User>> = users().get_user(activity.voice_state.user_id).into_iter().collect();
    for user in &activity.participant_users {
        match people.iter_mut().find(|known| known.id == user.id) {
            Some(known) => *known = user.clone(),
            None => people.push(user.clone()),
        }
    }
    let mut order = snapshot.replace(Default::default());
    let sorted = sort_voice_participant_items_with_snapshot(people, &mut order, activity.guild, Some(activity.channel), |user| {
        (user.id.to_string().into(), user.id)
    });
    snapshot.set(order);
    sorted
}

#[component]
pub fn VoiceActivityCard(activity: VoiceActivity, on_navigate: Option<Callback>) -> Node {
    let (guild, channel) = (activity.guild, activity.channel);
    let is_stage = channels().get_channel(channel).is_some_and(|channel| channel.is_stage());
    let here = slots::VOICE_CONNECTION.call(());
    let is_connected = here.channel == Some(channel) && here.guild == guild;
    let leave = Callback::new(move |()| {
        if let Some(on_navigate) = &on_navigate {
            on_navigate.run();
        }
    });
    let open = Callback::new(with!((leave) move |()| {
        go_to(guild, channel);
        leave.run();
    }));
    let stream = slots::USE_STREAM_WATCH.call(StreamWatchAsked { activity: activity.clone(), on_connected: leave });
    let join = slots::USE_VOICE_JOIN.call(VoiceJoinAsked { guild, channel, on_connected: open.clone() });
    let people = use_people(&activity);
    let people_label = if people.is_empty() {
        tr!("Participants")
    } else {
        let names: Vec<Str> = people.iter().map(|user| get_nickname(user, guild, Some(channel))).collect();
        tr!("Participants: {names}", names = names.join(", "))
    };
    let button_label = match (is_connected, is_stage) {
        (true, true) => tr!("Open stage"),
        (true, false) => tr!("Open voice"),
        (false, true) => tr!("Join"),
        (false, false) => tr!("Join voice"),
    };
    let refused = !is_connected && !join.can_join;
    let icon = |flx: &'static str| {
        if is_stage {
            channel_icon(channel_types::GUILD_STAGE_VOICE, styles::actionIcon, flx)
        } else {
            jsx! { <PhoneIcon weight="fill" className={styles::actionIcon} data-flx={flx} /> }
        }
    };
    let action = if refused {
        let reason = if is_stage { tr!("You can't join this stage") } else { tr!("You can't join this voice channel") };
        jsx! {
            <Tooltip text={reason} maxWidth={TooltipMaxWidth::Xl}>
                <div style={style! { "width" => "100%" }} data-flx="user.profile.voice-activity-card.div">
                    <Button compact fitContainer disabled leftIcon={icon("user.profile.voice-activity-card.action-icon")}
                        className={styles::actionButton} data-flx="user.profile.voice-activity-card.action-button">
                        {button_label}
                    </Button>
                </div>
            </Tooltip>
        }
    } else {
        let click = move || {
            if is_connected {
                open.run();
            } else if let Some(join) = &join.join {
                join.run();
            }
        };
        jsx! {
            <Button compact fitContainer onClick={click} leftIcon={icon("user.profile.voice-activity-card.action-icon--2")}
                className={styles::actionButton} submitting={join.is_pending}
                data-flx="user.profile.voice-activity-card.action-button.join-or-open-voice">
                {button_label}
            </Button>
        }
    };
    let what = if activity.is_streaming {
        jsx! {
            <>
                <span className={cx![styles::activityLabel, styles::streamingLabel]} data-flx="user.profile.voice-activity-card.activity-label">
                    <Trans>"Streaming"</Trans>
                </span>
                <span className={live::liveBadge} data-flx="ui.live-badge.live-badge">{tr!("Live")}</span>
            </>
        }
    } else {
        jsx! {
            <span className={styles::activityLabel} data-flx="user.profile.voice-activity-card.activity-label--2">
                <Trans>{if is_stage { "In a stage" } else { "In voice" }}</Trans>
            </span>
        }
    };
    jsx! {
        <div className={styles::card} data-flx="user.profile.voice-activity-card.card">
            <div className={styles::headerContextGroup} data-flx="user.profile.voice-activity-card.header-context-group">
                <div className={styles::headerRow} data-flx="user.profile.voice-activity-card.header-row">
                    <div className={styles::headerLeft} data-flx="user.profile.voice-activity-card.header-left">{what}</div>
                </div>
                <VoiceActivityContext guild={guild} channel={channel} userId={activity.voice_state.user_id} />
            </div>
            {(!people.is_empty()).then(|| jsx! {
                <div className={styles::participantsRow} role="group" aria-label={people_label}
                    data-flx="user.profile.voice-activity-card.participants-row">
                    <AvatarStack size={20} maxVisible={5} users={people} guildId={guild} channelId={channel} />
                </div>
            })}
            {(activity.is_streaming && activity.stream_key.is_some()).then(|| stream_preview(&stream))}
            <div className={styles::actionRow} data-flx="user.profile.voice-activity-card.action-row">{action}</div>
        </div>
    }
}

/// Where the call is, as a button that goes there.
#[component]
fn VoiceActivityContext(guild: Option<Id>, channel: Id, user_id: Id) -> Node {
    let Some(channel) = channels().get_channel(channel) else { return Node::Empty };
    let channel_id = channel.id;
    if let Some(community) = guild.and_then(|guild| guilds().get_guild(guild)) {
        let channel_name = channel.name.clone().unwrap_or_default();
        let context_name = match (community.name.is_empty(), channel_name.is_empty()) {
            (false, false) => format!("{} · {channel_name}", community.name),
            (true, _) => channel_name.trim().to_owned(),
            (_, true) => community.name.trim().to_owned(),
        };
        let icon = if channel.is_stage() {
            channel_icon(channel_types::GUILD_STAGE_VOICE, styles::contextIcon, "user.profile.voice-activity-card.voice-activity-context.context-stage-icon")
        } else {
            channel_icon(channel_types::GUILD_VOICE, styles::contextIcon, "user.profile.voice-activity-card.voice-activity-context.context-icon")
        };
        return jsx! {
            <button type="button" className={styles::contextButton} onClick={move || go_to(guild, channel_id)}
                aria-label={tr!("Open {contextName}", contextName = context_name)}
                data-flx="user.profile.voice-activity-card.voice-activity-context.context-button.guild-navigate">
                <Tooltip text={&community.name}>
                    <div data-flx="user.profile.voice-activity-card.voice-activity-context.div">
                        <GuildIcon id={community.id} name={&community.name} icon={community.icon.clone()} className={styles::contextGuildIcon}
                            sizePx={16.0} data-flx="user.profile.voice-activity-card.voice-activity-context.context-guild-icon" />
                    </div>
                </Tooltip>
                <CaretRightIcon weight="bold" className={cx![css::DirectionalIcons::mirrored, styles::contextChevron]}
                    data-flx="user.profile.voice-activity-card.voice-activity-context.context-chevron" />
                {icon}
                <span className={styles::contextChannelName}
                    data-flx="user.profile.voice-activity-card.voice-activity-context.context-channel-name">
                    {channel_name}
                </span>
            </button>
        };
    }
    // The two private kinds differ in the picture, the sign before the name and the end of their `data-flx`.
    let (name, sign, picture, number) = if channel.is_group_dm() {
        (get_dm_display_name(&channel), "", group_dm_avatar(&channel, 16), ["", "--2", ""])
    } else {
        let other = channel.recipient_ids.iter().copied().find(|id| *id != user_id).filter(|_| channel.is_dm());
        let Some(other) = other.and_then(|id| users().get_user(id)) else { return Node::Empty };
        let name = get_nickname(&other, NameScope::default(), None);
        (name, "@", jsx! { <Avatar user={other} size={16} /> }, ["--2", "--3", "--2"])
    };
    let flx = |part: &str, number: &str| format!("user.profile.voice-activity-card.voice-activity-context.{part}{number}");
    jsx! {
        <button type="button" className={styles::contextButton} onClick={move || go_to(None, channel_id)}
            aria-label={tr!("Open {displayName}", displayName = format!("{sign}{name}"))}
            data-flx={flx("context-button.dm-navigate", number[0])}>
            <Tooltip text={&name}>
                <div className={styles::contextDmAvatar} data-flx={flx("context-dm-avatar", number[2])}>{picture}</div>
            </Tooltip>
            <span className={styles::contextChannelName} data-flx={flx("context-channel-name", number[1])}>{format!("{sign}{name}")}</span>
        </button>
    }
}

fn stream_preview(stream: &StreamWatch) -> Node {
    let is_disabled = !stream.can_watch || stream.is_pending_join || stream.is_watching || stream.is_submitting;
    let label = if stream.is_watching { tr!("Watching") } else { tr!("Watch stream") };
    let watch = stream.watch.clone().filter(|_| !is_disabled);
    let click = with!((watch) move |event: MouseEvent| {
        if let Some(watch) = &watch {
            event.stop_propagation();
            watch.run();
        }
    });
    let key_down = move |event: KeyboardEvent| {
        if let Some(watch) = watch.as_ref().filter(|_| ui_base::utils::keyboard_utils::is_keyboard_activation_key(&event.key())) {
            event.prevent_default();
            event.stop_propagation();
            watch.run();
        }
    };
    let picture = match &stream.preview_url {
        Some(url) => jsx! {
            <img src={url} alt={tr!("Stream preview")} className={styles::previewImage}
                data-flx="user.profile.voice-activity-card.stream-preview-section.preview-image" />
        },
        None => jsx! {
            <div className={styles::previewFallback} data-flx="user.profile.voice-activity-card.stream-preview-section.preview-fallback">
                {if stream.is_preview_loading { jsx! { <Spinner size={SpinnerSize::Small} /> } } else { jsx! { <>{tr!("No preview yet")}</> } }}
            </div>
        },
    };
    jsx! {
        <div className={cx![styles::previewContainer, (stream.is_submitting, styles::previewSubmitting)]} onClick={click} role="button"
            tabIndex={if is_disabled { -1 } else { 0 }} aria-label={&label} aria-disabled={is_disabled} onKeyDown={key_down}
            data-flx="user.profile.voice-activity-card.stream-preview-section.preview-container.click">
            {picture}
            {(!is_disabled).then(|| jsx! {
                <div className={styles::previewHoverOverlay}
                    data-flx="user.profile.voice-activity-card.stream-preview-section.preview-hover-overlay">
                    <span className={styles::previewHoverText}
                        data-flx="user.profile.voice-activity-card.stream-preview-section.preview-hover-text">
                        {label}
                    </span>
                </div>
            })}
        </div>
    }
}
