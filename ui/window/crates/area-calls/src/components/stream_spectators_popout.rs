// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{StreamSpectatorsPopout.tsx, useStreamSpectators.ts}

use super::hover_popout::HoverPopoutSurface;
use crate::awaiting::with_user_popout;
use crate::engine::connection::connection;
use crate::menus::{open_voice_participant_menu, MenuSource, MenuSurface, VoiceParticipantMenu};
use base::time::local_number;
use base::{tr, Id};
use css::StreamSpectatorsPopout as styles;
use icons::{DesktopIcon, DeviceMobileIcon, Weight};
use shared::avatar_with_presence::AvatarWithPresence;
use std::rc::Rc;
use ::state::user::locale_utils::get_formatting_locale;
use ::state::user::nickname_utils::get_nickname;
use ::state::voice::voice_participant_sort_utils::{sort_voice_participant_items_with_snapshot, VoiceParticipantSortSnapshot};
use ::state::voice::voice_permission_utils::is_participant_voice_permission_muted;
use ::state::{users, voice_states, User};
use ui_base::floating::*;
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct Spectator {
    pub user: Rc<User>,
    pub connection: Str,
    pub is_mobile: bool,
}

/// Who watches this shared screen, without the one who shares and this window.
pub fn use_stream_spectators(stream_key: Option<&Str>, streamer: Id) -> Vec<Spectator> {
    let snapshot = use_ref(VoiceParticipantSortSnapshot::default);
    let Some(stream_key) = stream_key else { return Vec::new() };
    let own = connection().connection_id();
    let mut watching: Vec<Spectator> = Vec::new();
    for state in voice_states().get_connection_voice_states() {
        let Some(connection) = state.connection_id.cloned() else { continue };
        let watches = state.viewer_stream_keys.cloned().is_some_and(|keys| keys.contains(stream_key));
        let is_known = watching.iter().any(|known| known.connection == connection);
        if watches && own.as_ref() != Some(&connection) && state.user_id != streamer && !is_known {
            let is_mobile = state.is_mobile.or(false);
            watching.extend(users().get_user(state.user_id).map(|user| Spectator { user, connection, is_mobile }));
        }
    }
    let member = |one: &Spectator| (format!("{}:{}", one.user.id, one.connection).into(), one.user.id);
    snapshot.update(|snapshot| sort_voice_participant_items_with_snapshot(watching, snapshot, None, None, member))
}

/// Who watches, below its only child; stays while the small profile of one of them is open.
#[component]
pub fn StreamSpectatorsPopout(
    spectators: Vec<Spectator>,
    guild: Option<Id>,
    channel: Option<Id>,
    on_open_change: Option<Callback<bool>>,
    children: Node,
) -> Node {
    let open = use_state(|| false);
    let has_profile = use_ref(|| false);
    let change = use_latest(move |is_open: bool| {
        if !is_open && has_profile.get() {
            return;
        }
        open.set(is_open);
        if let Some(on_open_change) = &on_open_change {
            on_open_change.call(is_open);
        }
    });
    let floating = use_floating(FloatingOptions {
        open: Some(open.get()),
        on_open_change: Some(use_callback((), with!((change) move |told: OpenChange| change.call(told.open)))),
        placement: Placement::BOTTOM_START,
        middleware: vec![offset(8), flip(()), shift(8.0)],
        while_mounted: Some(AutoUpdate::default()),
        ..FloatingOptions::default()
    });
    let open_delay = use_callback((), |()| 200);
    let hover = use_hover(&floating, Hover { open_delay, close_delay: 500, safe_polygon: Some(4.0), ..Hover::default() });
    let interactions = use_interactions([hover]);
    if spectators.is_empty() {
        return children;
    }
    let stop = |event: MouseEvent| event.stop_propagation();
    let enter = move |event: PointerEvent| {
        if event.pointer_type() != "touch" {
            change.call(true);
        }
    };
    let surface = interactions.floating(Attrs::new().on("pointerenter", enter).on("mousedown", stop).on("click", stop));
    let child = children.only();
    let own = child.attrs().refer(floating.set_reference.clone());
    let count = local_number(spectators.len() as f64, &get_formatting_locale(), "{}");
    let on_profile = Callback::new(move |is_open: bool| has_profile.set(is_open));
    let rows = spectators.iter().map(|one| jsx! {
        <SpectatorRow key={format!("{}_{}", one.user.id, one.connection)} spectator={one.clone()} guild={guild} channel={channel}
            onProfile={&on_profile} />
    });
    let rows: Vec<Node> = rows.collect();
    jsx! {
        <>
            {child.with_own_attrs(interactions.reference(own))}
            <HoverPopoutSurface floating={floating} attrs={surface} zIndex="var(--z-index-popout)" flx="voice.stream-spectators-popout.div">
                <div className={styles::card} data-flx="voice.stream-spectators-popout.card">
                    <div className={styles::header} data-flx="voice.stream-spectators-popout.header">{tr!("Spectators - {count}", count)}</div>
                    <div className={styles::list} role="group" aria-label={tr!("Spectators")} data-flx="voice.stream-spectators-popout.list">
                        {rows}
                    </div>
                </div>
            </HoverPopoutSurface>
        </>
    }
}

#[component]
fn SpectatorRow(spectator: Spectator, guild: Option<Id>, channel: Option<Id>, on_profile: Callback<bool>) -> Node {
    let Spectator { user, connection, is_mobile } = spectator;
    let name = get_nickname(&user, guild, channel);
    let state = voice_states().get_voice_state_by_connection_id(&connection);
    let is_current_user = users().current_user_id() == Some(user.id);
    let is_permission_muted = is_participant_voice_permission_muted(state.as_deref(), guild, channel, is_current_user);
    let has = |of: fn(&base::wire::VoiceState) -> bool| state.as_deref().is_some_and(of);
    let deafened = has(|state| state.self_deaf.or(false));
    let muted = is_permission_muted || deafened || has(|state| state.self_mute.or(false));
    let id = user.id;
    let menu = with!((user) move |event: MouseEvent| {
        open_voice_participant_menu(&event, VoiceParticipantMenu {
            user: user.clone(),
            guild,
            connection: Some(connection.clone()),
            surface: MenuSurface::StreamSpectatorList,
            source: MenuSource::Participant,
            is_grouped_item: false,
            is_parent_grouped_item: false,
            group_contains_local_connection: false,
            device_group: None,
        });
    });
    with_user_popout(id, guild, "left-start", Some(on_profile), jsx! {
        <div className={styles::spectatorRow} role="button" tabIndex={0} onContextMenu={menu}
            aria-label={tr!("View profile for {displayName}", displayName = name.clone())}
            data-flx="voice.stream-spectators-popout.spectator-row.spectator-row.context-menu">
            <AvatarWithPresence user={user} size={24} muted={muted} deafened={deafened} guildId={guild} />
            <span className={styles::spectatorName} data-flx="voice.stream-spectators-popout.spectator-row.spectator-name">{name}</span>
            <span className={styles::spectatorDevice} data-flx="voice.stream-spectators-popout.spectator-row.spectator-device">
                {if is_mobile {
                    jsx! { <DeviceMobileIcon size={14} weight={Weight::Bold} data-flx="voice.stream-spectators-popout.spectator-row.device-mobile-icon" /> }
                } else {
                    jsx! { <DesktopIcon size={14} weight={Weight::Bold} data-flx="voice.stream-spectators-popout.spectator-row.desktop-icon" /> }
                }}
            </span>
        </div>
    })
}
