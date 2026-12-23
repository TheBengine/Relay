// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/VoiceParticipantItem.tsx

use super::VoiceStateIcons;
use crate::awaiting::{open_voice_participant_menu, with_stream_watch_hover, with_user_popout, MenuSource, MenuSurface, VoiceParticipantMenu};
use crate::components::voice_participant_display_state::{resolve_voice_participant_display_state, OwnState};
use crate::engine::connection::connection;
use crate::engine::stream_keys::get_stream_key;
use crate::engine::voice_participant_identity::build_voice_participant_identity;
use crate::hooks::stream_watch::{select_call_channel, use_stream_watch_state};
use crate::hooks::use_stream_watch_double_click::use_stream_watch_double_click;
use crate::relay::participants::participants;
use base::constants::channel_constants::channel_types::GUILD_VOICE;
use base::wire::VoiceState;
use base::{tr, Id, Permissions};
use css::{ChannelItemSurface, VoiceParticipantItem as styles};
use icons::{DesktopIcon, DeviceMobileIcon, Weight};
use shared::avatar_with_presence::AvatarWithPresence;
use shared::dnd_types::{DragItem, DragItemType};
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use std::rc::Rc;
use ::state::permissions::permission::On;
use ::state::user::nickname_utils::get_nickname;
use ::state::voice::voice_permission_utils::is_participant_voice_permission_muted;
use ::state::{permission, User};
use ui_base::dnd::{use_drag, DragSpec};
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// `is_grouped_item`: one of several devices of a person, named by what it is.
#[component]
pub fn VoiceParticipantItem(
    user: Rc<User>,
    voice_state: Rc<VoiceState>,
    guild: Id,
    is_grouped_item: bool,
    is_current_user_connection: bool,
    is_current_user: bool,
) -> Node {
    let state = &voice_state;
    let connection_id = state.connection_id.cloned().unwrap_or_default();
    let participant = participants().get(user.id, &connection_id);
    let channel = state.channel_id.cloned().or_else(|| connection().channel());
    let can_drag = permission().can(Permissions::MOVE_MEMBERS, On::Guild(guild)) && channel.is_some();
    let popout_open = use_state(|| false);
    let row_ref = use_ref(|| None::<web::Element>);
    let is_menu_open = use_context_menu_hover_state(row_ref, true);
    let item = DragItem {
        kind: DragItemType::VoiceParticipant,
        id: user.id,
        channel_type: GUILD_VOICE,
        parent_id: None,
        guild_id: guild,
        user_id: Some(user.id),
        current_channel_id: channel,
    };
    let (is_dragging, drag_ref, _) = use_drag((item, can_drag), || {
        DragSpec::new(item.kind.as_str()).item(item).can_drag(can_drag).collect(|monitor| monitor.is_dragging())
    });
    let connector = use_callback(drag_ref.clone(), move |node: Option<web::Element>| {
        drag_ref.call(node.clone());
        row_ref.set(node);
    });
    let permission_muted = is_participant_voice_permission_muted(Some(state), Some(guild), channel, is_current_user);
    let own = is_current_user_connection.then(OwnState::now);
    let shown = resolve_voice_participant_display_state(participant.as_ref(), Some(state), own, permission_muted);
    let source = if shown.camera_on {
        MenuSource::ParticipantWithCamera
    } else if shown.streaming {
        MenuSource::ParticipantWithScreenShare
    } else {
        MenuSource::Participant
    };
    let stream_key = get_stream_key(Some(guild), channel, &connection_id);
    let shows_stream_hover = shown.streaming && !connection_id.is_empty();
    let watch = use_stream_watch_state(stream_key.clone(), Some(guild), channel);
    let identity = shows_stream_hover.then(|| build_voice_participant_identity(user.id, &connection_id));
    let (on_click, on_double_click) =
        use_stream_watch_double_click(identity, Some(guild), channel, watch, move || select_call_channel(Some(guild), channel));
    let nickname = get_nickname(&user, guild, channel);
    let on_context_menu = with!((user, nickname, connection_id) move |e: MouseEvent| {
        open_voice_participant_menu(&e, VoiceParticipantMenu {
            user: user.clone(),
            participant_name: nickname.clone(),
            guild: Some(guild),
            channel: None,
            connection: Some(connection_id.clone()),
            surface: MenuSurface::ParticipantList,
            source: source.clone(),
            is_grouped_item,
            is_parent_grouped_item: false,
            group_contains_local_connection: false,
            device_group: None,
        });
    });
    let is_mobile = state.is_mobile.or(false);
    let display_name = match (is_grouped_item, is_mobile) {
        (false, _) => nickname,
        (true, true) => tr!("Mobile device"),
        (true, false) => tr!("Desktop device"),
    };
    let speaking = shown.speaking;
    let current_connection = is_current_user_connection && !speaking;
    let name_class = |is_current: bool| {
        cx![
            styles::participantName,
            speaking.then_some(styles::participantNameSpeaking),
            (is_current && !speaking).then_some(styles::participantNameCurrent)
        ]
    };
    let face = if is_grouped_item {
        jsx! {
            <div className={cx![
                    styles::deviceIcon,
                    speaking.then_some(styles::deviceIconSpeaking),
                    current_connection.then_some(styles::deviceIconCurrent)
                ]} data-flx="app.voice-participant-item.device-icon">
                {if is_mobile {
                    jsx! { <DeviceMobileIcon className={styles::iconContainer} weight={Weight::Fill} data-flx="app.voice-participant-item.icon-container" /> }
                } else {
                    jsx! { <DesktopIcon className={styles::iconContainer} weight={Weight::Fill} data-flx="app.voice-participant-item.icon-container" /> }
                }}
            </div>
            <Tooltip text={&display_name}>
                <span className={name_class(is_current_user_connection)} data-flx="app.voice-participant-item.participant-name">{&display_name}</span>
            </Tooltip>
        }
    } else {
        jsx! {
            <AvatarWithPresence user={&user} size={20} speaking={speaking} guildId={guild} />
            <span className={name_class(is_current_user)} data-flx="app.voice-participant-item.participant-name--2">{&display_name}</span>
        }
    };
    let has_icons =
        shown.camera_on || shown.streaming || shown.self_mute || shown.self_deaf || shown.guild_mute || shown.guild_deaf;
    let row = jsx! {
        <FocusRing offset={-2} ringClassName={ChannelItemSurface::channelItemFocusRing} data-flx="app.voice-participant-item.focus-ring">
            <div ref={connector}
                className={cx![
                    styles::participantRow,
                    is_grouped_item.then_some(styles::participantRowDevice),
                    speaking.then_some(styles::participantRowSpeaking),
                    is_dragging.then_some(styles::participantRowDragging),
                    current_connection.then_some(styles::participantRowCurrentConnection),
                    popout_open.get().then_some(styles::participantRowPopoutOpen),
                    is_menu_open.then_some(styles::participantRowContextMenuActive)
                ]}
                onClick={on_click}
                onContextMenu={on_context_menu}
                onDoubleClick={on_double_click}
                data-long-press-owner="true"
                role={(!is_grouped_item).then_some("button")}
                tabIndex={if is_grouped_item { -1 } else { 0 }}
                aria-label={(!is_grouped_item).then(|| tr!("Open profile for {displayName}", displayName = &display_name))}
                data-flx="app.voice-participant-item.participant-row.click">
                {face}
                {has_icons.then(|| jsx! {
                    <div className={styles::iconsContainer} data-flx="app.voice-participant-item.icons-container">
                        <VoiceStateIcons
                            isSelfMuted={shown.self_mute}
                            isSelfDeafened={shown.self_deaf}
                            isGuildMuted={shown.guild_mute}
                            isGuildDeafened={shown.guild_deaf}
                            isPermissionMuted={permission_muted}
                            isCurrentUser={is_current_user}
                            isCameraOn={shown.camera_on}
                            isScreenSharing={shown.streaming}
                            className={styles::flexShrinkZero} />
                    </div>
                })}
            </div>
        </FocusRing>
    };
    let row = with_stream_watch_hover(shows_stream_hover, stream_key, Some(guild), channel, row);
    if is_grouped_item {
        return row;
    }
    with_user_popout(user.id, Some(guild), "right-start", Some(Callback::new(move |open| popout_open.set(open))), row)
}
