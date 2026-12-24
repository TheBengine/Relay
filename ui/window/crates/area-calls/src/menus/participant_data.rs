// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/VoiceParticipantMenuData.tsx

// Windows for one person ("Pop out user") are not offered by Relay, nor are ids to copy, but of one's own devices; stage
// channels are never listed.

use super::participant_moderation::{bulk_actions, moderation_actions, relationship_actions};
use super::voice_participant_context_menu::{FocusOn, MenuSource, MenuSurface, VoiceParticipantMenu};
use crate::commands::call_utils::{self, CallKind};
use crate::commands::voice_state_commands::*;
use crate::components::relay_camera_preview;
use crate::components::voice_settings_menus::open_voice_video_settings;
use crate::engine::connection::{connection, DisconnectReason};
use crate::engine::media_engine::media_engine;
use crate::engine::voice_participant_identity::build_voice_participant_identity;
use crate::relay::participants::participants;
use crate::state::call_media_prefs::call_media_prefs;
use crate::state::participant_volume::{connection_volumes, entrance_sound_listener_prefs, participant_volume};
use crate::state::voice_call_layout::{voice_call_layout, LayoutMode, PinnedSource};
use crate::state::voice_settings::{voice_settings, ViewSetting};
use base::constants::channel_constants::TEXT_BASED_CHANNEL_TYPES;
use base::constants::user_constants::relationship_types;
use base::wire::VoiceState;
use base::{tr, Id, Permissions};
use std::rc::Rc;
use ::state::component_bus::INSERT_MENTION;
use ::state::guild::guild_moderation_capability_utils::use_guild_member_moderation_capabilities;
use ::state::permissions::permission::On;
use ::state::slots::{PersonAction, PersonActionKind, RecordDebug, CHANGE_FRIEND_NICKNAME, PERSON_ACTION, RECORD_DEBUG};
use ::state::user::locale_utils::get_formatting_locale;
use ::state::user::user_profile_commands::open_user_profile;
use ::state::{
    call_state, channels, guild_members, permission, relationships, runtime_config, selected_channel, user_settings, users, voice_states,
};
use ::state::{GuildMember, User};
use ui::action_menu::context_menu_icons::*;
use ui::action_menu::{menu_group, MenuData, MenuEntry};
use ui::commands::text_copy_commands;
use ui::utils::percentage_formatting::format_rounded_percentage;
use view::prelude::*;

pub struct Asked {
    pub user: Rc<User>,
    pub guild: Option<Id>,
    pub connection: Option<Str>,
    pub member: Option<Rc<GuildMember>>,
    pub is_current_user: bool,
    pub is_grouped_item: bool,
    pub is_parent_grouped_item: bool,
    pub on_close: Callback,
}

/// Where the person and oneself are connected.
pub struct Connections {
    /// Of the person in this community.
    pub of_user: Vec<Rc<VoiceState>>,
    pub can_move_members: bool,
    pub is_current_user_connected: bool,
}

pub struct ParticipantMenuData {
    pub asked: Asked,
    pub connections: Connections,
    /// Before and after what a community does with the person.
    pub leading: MenuData,
    pub trailing: MenuData,
}

/// Closes the menu first.
pub fn closes(on_close: &Callback, then: impl Fn() + 'static) -> impl Fn() + 'static {
    let on_close = on_close.clone();
    move || {
        on_close.run();
        then();
    }
}
/// Closes the menu afterwards.
fn then_closes(on_close: &Callback, first: impl Fn() + 'static) -> impl Fn() + 'static {
    let on_close = on_close.clone();
    move || {
        first();
        on_close.run();
    }
}

fn percent_slider(label: Str, value: f64, set: impl Fn(f64) + 'static) -> MenuEntry {
    MenuEntry::slider(label, value, 0.0..=200.0, set).format(|value| format_rounded_percentage(&get_formatting_locale(), value).into())
}

fn volume_controls(user: Id, id: Option<&Str>) -> Vec<MenuEntry> {
    let of_user = percent_slider(tr!("User volume"), participant_volume().volume(user), move |percent| {
        participant_volume().set_volume(user, percent);
    });
    let of_connection = id.filter(|_| voice_settings().show_connection_volume_controls()).map(|id| {
        let of = id.clone();
        percent_slider(tr!("Connection volume"), connection_volumes().get(id), move |percent| connection_volumes().set(&of, percent))
    });
    menu_group![of_user, of_connection]
}

fn entrance_sound_controls(user: Id) -> MenuEntry {
    let prefs = entrance_sound_listener_prefs();
    let muted = MenuEntry::checkbox(tr!("Mute entrance sound"), prefs.is_muted(user), move |on| prefs.set_muted(user, on));
    let volume = percent_slider(tr!("Entrance sound volume"), prefs.volume(user), move |percent| prefs.set_volume(user, percent));
    MenuEntry::submenu(tr!("Entrance sound"), vec![muted, volume])
}

fn copy_device_id(id: &Str, on_close: &Callback) -> MenuEntry {
    let id = id.clone();
    let copy = then_closes(on_close, move || {
        let id = id.clone();
        view::spawn(async move {
            text_copy_commands::copy(&id, true).await;
        });
    });
    MenuEntry::action(tr!("Copy device ID"), copy).icon(jsx! { <CopyIdIcon /> })
}

fn has_active_direct_call_with_user(user: Id) -> bool {
    // Hides every "Start voice call" for people who are not friends, as in the present window.
    if !relationships().can_call(user) {
        return true;
    }
    let conversations = channels().dm_channels();
    let has = conversations
        .iter()
        .any(|channel| channel.is_dm() && channel.recipient_ids.contains(&user) && call_state().has_active_call(channel.id));
    has
}

fn primary_actions(menu: &VoiceParticipantMenu, asked: &Asked, connections: &Connections) -> Vec<MenuEntry> {
    let (user, guild, on_close) = (asked.user.id, asked.guild, &asked.on_close);
    let is_other = !asked.is_current_user;
    let is_blocked = relationships().get_relationship(user).is_some_and(|known| known.kind == relationship_types::BLOCKED);
    let direct_messages = !runtime_config().direct_messages_disabled();
    let mut entries = vec![MenuEntry::action(tr!("View profile"), closes(on_close, move || {
        open_user_profile(user, guild, false);
    }))
        .icon(jsx! { <ViewProfileIcon /> })];
    let focused = selected_channel().current_channel_id().and_then(|id| channels().get_channel(id));
    let can_mention = focused.is_some_and(|channel| {
        TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind)
            && permission().can(Permissions::SEND_MESSAGES, On::either(Some(channel.id), channel.guild_id))
    });
    if menu.surface == MenuSurface::ParticipantList && can_mention {
        let mention = closes(on_close, move || INSERT_MENTION.dispatch(user));
        entries.push(MenuEntry::action(tr!("Mention"), mention).icon(jsx! { <MentionUserIcon /> }));
    }
    if is_other && direct_messages {
        let action = PersonAction { kind: PersonActionKind::Message, user: asked.user.clone(), guild };
        let message = closes(on_close, move || PERSON_ACTION.call(action.clone()));
        let label = if is_blocked { tr!("Open DM") } else { tr!("Message") };
        entries.push(MenuEntry::action(label, message).icon(jsx! { <MessageUserIcon /> }));
    }
    if is_other && !asked.user.bot && direct_messages && !has_active_direct_call_with_user(user) {
        let call = closes(on_close, move || call_utils::start_call_with_user(user, false, CallKind::Voice));
        entries.push(MenuEntry::action(tr!("Start voice call"), call).icon(jsx! { <VoiceCallIcon /> }));
    }
    if is_other {
        let note = closes(on_close, move || {
            open_user_profile(user, guild, true);
        });
        entries.push(MenuEntry::action(tr!("Add note"), note).icon(jsx! { <AddNoteIcon /> }));
    }
    if let Some(group) = &menu.device_group {
        let has_group = group.device_connection_count > 1 || connections.of_user.len() > 1;
        let toggle = then_closes(on_close, { let on_toggle = group.on_toggle.clone(); move || on_toggle.run() });
        if has_group && group.hidden_connection_count > 0 {
            let count = group.hidden_connection_count;
            let label = tr!("{count, plural, one {Expand # other device} other {Expand # other devices}}", count);
            entries.push(MenuEntry::action(label, toggle).icon(jsx! { <ExpandIcon /> }));
        } else if has_group && group.is_expanded {
            entries.push(MenuEntry::action(tr!("Collapse devices"), toggle).icon(jsx! { <CollapseIcon /> }));
        }
    }
    entries
}

fn focus_action(asked: &Asked, id: &Str, source: PinnedSource) -> MenuEntry {
    let layout = voice_call_layout();
    let identity = build_voice_participant_identity(asked.user.id, id);
    let is_focused = layout.pinned_participant_identity().as_ref() == Some(&identity)
        && layout.pinned_participant_source().is_none_or(|pinned| pinned == source);
    if is_focused {
        let unfocus = then_closes(&asked.on_close, || {
            voice_call_layout().set_pinned_participant(None, None);
            voice_call_layout().set_layout_mode(LayoutMode::Grid);
        });
        return MenuEntry::action(tr!("Unfocus"), unfocus).icon(jsx! { <UnfocusIcon /> });
    }
    let focus = then_closes(&asked.on_close, move || {
        voice_call_layout().set_layout_mode(LayoutMode::Focus);
        voice_call_layout().set_pinned_participant(Some(identity.clone()), Some(source));
    });
    let several = voice_states().get_voice_states_of_user(asked.user.id).len() > 1;
    let label = if several { tr!("Focus this device") } else { tr!("Focus this person") };
    MenuEntry::action(label, focus).icon(jsx! { <FocusIcon /> })
}

/// What one does to one's own devices: beside the sound, only from the list of devices.
struct OwnControls {
    voice: Vec<MenuEntry>,
    media: Vec<MenuEntry>,
    volume: Vec<MenuEntry>,
    advanced: Vec<MenuEntry>,
}

fn own_controls(menu: &VoiceParticipantMenu, asked: &Asked, connections: &Connections, own: Option<&Str>) -> OwnControls {
    let on_close = &asked.on_close;
    let is_device_scoped = asked.is_grouped_item || asked.is_parent_grouped_item;
    let is_root = !asked.is_parent_grouped_item || menu.group_contains_local_connection;
    let state_of = |id: Option<&Str>| id.and_then(|id| voice_states().get_voice_state_by_connection_id(id));
    let mut controls = OwnControls { voice: Vec::new(), media: Vec::new(), volume: Vec::new(), advanced: Vec::new() };
    let other = asked.connection.as_ref().filter(|id| asked.is_grouped_item || Some(*id) != own);
    if let Some(id) = other {
        let state = state_of(Some(id));
        let microphone = get_self_microphone_state(Some(id));
        let (mute, deafen, camera, stream) = (id.clone(), id.clone(), id.clone(), id.clone());
        controls.voice.push(
            MenuEntry::checkbox(tr!("Mute device"), microphone.muted, move |_| toggle_self_mute_for_connection(&mute))
                .disabled(microphone.locked),
        );
        let is_deafened = state.as_ref().is_some_and(|state| state.self_deaf.or(false));
        controls.voice.push(MenuEntry::checkbox(tr!("Deafen device"), is_deafened, move |_| toggle_self_deafen_for_connection(&deafen)));
        if is_device_scoped && state.as_ref().is_some_and(|state| state.self_video.or(false)) {
            let off = then_closes(on_close, move || turn_off_camera_for_connection(&camera));
            controls.voice.push(MenuEntry::action(tr!("Turn off device camera"), off).icon(jsx! { <TurnOffCameraIcon /> }));
        }
        if is_device_scoped && state.as_ref().is_some_and(|state| state.self_stream.or(false)) {
            let off = then_closes(on_close, move || turn_off_stream_for_connection(&stream));
            controls.voice.push(MenuEntry::action(tr!("Turn off device stream"), off).icon(jsx! { <TurnOffStreamIcon /> }));
        }
        if is_device_scoped {
            controls.advanced.push(copy_device_id(id, on_close));
        }
    } else if let Some(id) = own.filter(|_| is_root) {
        let state = state_of(Some(id));
        let microphone = get_self_microphone_state(Some(id));
        let is_deafened = state.as_ref().is_some_and(|state| state.self_deaf.or(false));
        controls.voice.push(
            MenuEntry::checkbox(tr!("Mute"), microphone.muted, |_| toggle_self_mute()).disabled(microphone.locked),
        );
        controls.voice.push(MenuEntry::checkbox(tr!("Deafen"), is_deafened, |_| toggle_self_deaf()));
        if is_device_scoped {
            let (camera, stream) = (id.clone(), id.clone());
            if state.as_ref().is_some_and(|state| state.self_video.or(false)) {
                let off = then_closes(on_close, move || turn_off_camera_for_connection(&camera));
                controls.voice.push(MenuEntry::action(tr!("Turn off camera"), off).icon(jsx! { <TurnOffCameraIcon /> }));
            }
            if state.as_ref().is_some_and(|state| state.self_stream.or(false)) {
                let off = then_closes(on_close, move || turn_off_stream_for_connection(&stream));
                controls.voice.push(MenuEntry::action(tr!("Turn off stream"), off).icon(jsx! { <TurnOffStreamIcon /> }));
            }
            let settings = {
                let on_close = on_close.clone();
                move || open_voice_video_settings(&on_close, None)
            };
            controls.media.push(MenuEntry::action(tr!("Voice & video settings"), settings).icon(jsx! { <SettingsIcon /> }));
            controls.advanced.push(copy_device_id(id, on_close));
        }
    }
    let target = asked.connection.as_ref().or(own.filter(|_| is_root));
    let target_guild = asked.guild.or_else(|| state_of(asked.connection.as_ref())?.guild_id.cloned());
    if let Some(target) = target.filter(|target| is_device_scoped && (Some(*target) == own || target_guild.is_some())) {
        let (is_this, target) = (Some(target) == own, target.clone());
        let disconnect = then_closes(on_close, move || {
            if is_this {
                media_engine().disconnect_from_voice_channel(DisconnectReason::User);
            } else {
                media_engine().disconnect_remote_device(target_guild, &target);
            }
        });
        let label = if asked.is_grouped_item { tr!("Disconnect device") } else { tr!("Disconnect") };
        controls.voice.push(MenuEntry::action(label, disconnect).icon(jsx! { <DisconnectIcon /> }).danger());
    }
    if let Some(id) = asked.connection.as_ref().filter(|id| Some(*id) != own && connections.is_current_user_connected) {
        controls.volume = volume_controls(asked.user.id, Some(id));
    }
    controls
}

/// Reads the stores: asked anew at each drawing.
pub fn use_voice_participant_menu_data(menu: &VoiceParticipantMenu, on_close: &Callback) -> ParticipantMenuData {
    let user = &menu.user;
    let guild = menu.guild;
    let asked = Asked {
        user: user.clone(),
        guild,
        connection: menu.connection.clone(),
        member: guild.and_then(|guild| guild_members().get_member(guild, user.id)),
        is_current_user: users().current_user_id() == Some(user.id),
        is_grouped_item: menu.is_grouped_item,
        is_parent_grouped_item: menu.is_parent_grouped_item,
        on_close: on_close.clone(),
    };
    let may = use_guild_member_moderation_capabilities(guild, user, asked.is_current_user, asked.member.as_deref());
    let own = connection().state();
    let own_id = connection().connection_id();
    let me = users().current_user_id();
    let all = voice_states().get_voice_states_of_user(user.id);
    let connections = Connections {
        of_user: all.iter().filter(|state| guild.is_some() && state.guild_id.cloned() == guild).cloned().collect(),
        can_move_members: guild.is_some_and(|guild| permission().can(Permissions::MOVE_MEMBERS, On::Guild(guild))),
        is_current_user_connected: own_id.is_some() || voice_states().get_current_user_voice_state(guild, me, None).is_some(),
    };
    let connection_state = asked.connection.as_ref().and_then(|id| voice_states().get_voice_state_by_connection_id(id));
    let is_here = |state: &Rc<VoiceState>| own.channel.is_some() && state.channel_id.cloned() == own.channel;
    let is_target_in_local_room = own.connected
        && own_id.is_some()
        && (connection_state.as_ref().is_some_and(is_here) || asked.connection.is_none() && all.iter().any(is_here));

    // The source has the menu of a camera only on a tile.
    let is_camera_source = menu.source == MenuSource::Camera && menu.surface == MenuSurface::CallTile;
    let is_camera_live = is_camera_source
        && (connection_state.as_ref().is_some_and(|state| state.self_video.or(false))
            || asked.connection.as_ref().and_then(|id| participants().get(user.id, id)).is_some_and(|one| one.camera));
    let focus = match &menu.source {
        MenuSource::ParticipantWith(FocusOn::Camera) => Some(PinnedSource::Camera),
        MenuSource::ParticipantWith(FocusOn::ScreenShare) => Some(PinnedSource::ScreenShare),
        MenuSource::Camera if is_camera_live || !is_camera_source => Some(PinnedSource::Camera),
        _ => None,
    };
    let focus = focus.filter(|_| is_target_in_local_room && matches!(menu.surface, MenuSurface::CallTile | MenuSurface::ParticipantList));
    let focus = focus.zip(asked.connection.as_ref()).map(|(source, id)| focus_action(&asked, id, source));

    let is_on_call = matches!(menu.surface, MenuSurface::CallTile | MenuSurface::CallAvatar);
    let mut media = Vec::new();
    if asked.is_current_user && !is_camera_live && is_on_call {
        let preview = closes(on_close, relay_camera_preview::open);
        media.push(MenuEntry::action(tr!("Preview camera"), preview).icon(jsx! { <ViewDetailsIcon /> }));
    }
    let mut relationship = Vec::new();
    let is_friend = relationships().get_relationship(user.id).is_some_and(|known| known.kind == relationship_types::FRIEND);
    if !asked.is_current_user && is_friend && !runtime_config().friends_disabled() {
        let id = user.id;
        let change = closes(on_close, move || CHANGE_FRIEND_NICKNAME.call(id));
        relationship.push(MenuEntry::action(tr!("Change friend nickname"), change).icon(jsx! { <ChangeNicknameIcon /> }));
    }
    relationship.extend(relationship_actions(&asked));

    let is_device_scoped = asked.is_grouped_item || asked.is_parent_grouped_item;
    let (voice, volume, mut advanced) = if asked.is_current_user {
        let controls = own_controls(menu, &asked, &connections, own_id.as_ref());
        media.extend(controls.media);
        (controls.voice, controls.volume, controls.advanced)
    } else {
        let id = user.id;
        let mute = MenuEntry::checkbox(tr!("Mute"), participant_volume().is_muted(id), move |on| participant_volume().set_muted(id, on));
        if let (Some(device), Some(call), true) = (&asked.connection, &own_id, is_target_in_local_room && is_camera_source) {
            let (call, identity) = (call.clone(), build_voice_participant_identity(id, device));
            let is_disabled = call_media_prefs().is_video_disabled(&call, &identity);
            let set = move |on| call_media_prefs().set_video_disabled(&call, &identity, on);
            media.push(MenuEntry::checkbox(tr!("Disable video locally"), is_disabled, set));
        }
        let copy = asked.connection.as_ref().filter(|_| is_device_scoped).map(|id| copy_device_id(id, on_close));
        (vec![mute, entrance_sound_controls(id)], volume_controls(id, asked.connection.as_ref()), menu_group![copy])
    };
    let (devices, all_disconnected) = bulk_actions(&asked, &connections, &may);
    let mut moderation = all_disconnected;
    moderation.extend(moderation_actions(&asked, &connections, &may));
    if user_settings().developer_mode() {
        let user = user.clone();
        let show = closes(on_close, move || {
            let record = serde_json::to_value(user.to_wire()).unwrap_or_default();
            RECORD_DEBUG.call(RecordDebug { label: tr!("User record"), title: tr!("User debug"), record });
        });
        advanced.push(MenuEntry::action(tr!("Debug user"), show).icon(jsx! { <DebugIcon /> }));
    }
    let shown = is_on_call.then(|| {
        let setting = ViewSetting::ShowNonVideoParticipants;
        MenuEntry::checkbox(tr!("Show non-video participants"), voice_settings().is(setting), move |on| voice_settings().set(setting, on))
    });

    let mut leading: MenuData = vec![primary_actions(menu, &asked, &connections)];
    let of_participant = menu_group![voice, focus, media, relationship];
    leading.extend(if asked.is_current_user { [of_participant, volume] } else { [volume, of_participant] });
    leading.push(devices);
    leading.retain(|group| !group.is_empty());
    let mut trailing: MenuData = vec![menu_group![shown], moderation, advanced];
    trailing.retain(|group| !group.is_empty());
    ParticipantMenuData { asked, connections, leading, trailing }
}
