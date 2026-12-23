// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/dm_channel_view/{CallParticipantsRow.tsx,shared.ts}

use crate::awaiting::{open_voice_participant_menu, MenuSource, MenuSurface, VoiceParticipantMenu};
use crate::components::voice_participant_avatar_entries::{display_name, VoiceParticipantAvatarEntry};
use base::{tr, Id};
use css::DMChannelView as styles;
use shared::avatar_with_presence::AvatarWithPresence;
use std::rc::Rc;
use ::state::slots::{MenuFor, USER_CONTEXT_MENU};
use ::state::voice::call_state::Call;
use ::state::{call_state, users, Channel, User};
use ui::commands::context_menu_commands::open_from_event;
use ui_base::motion::{self, AnimatePresence, Transition};
use ui_base::target;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

const CALL_AVATAR_MIN_SIZE: f64 = 40.0;
const CALL_AVATAR_DEFAULT_SIZE: f64 = 64.0;
const CALL_AVATAR_MAX_SIZE: f64 = 88.0;
const CALL_AVATAR_MIN_GAP: f64 = 8.0;
const CALL_AVATAR_MAX_GAP: f64 = 16.0;

/// Size of a picture and the space between two.
#[derive(Clone, Copy, PartialEq, Debug)]
struct LayoutMetrics {
    avatar_size: f64,
    gap: f64,
}

fn get_call_participant_layout_metrics(count: usize, width: f64, height: f64) -> LayoutMetrics {
    if count == 0 || width <= 0.0 || height <= 0.0 {
        return LayoutMetrics { avatar_size: CALL_AVATAR_DEFAULT_SIZE, gap: 12.0 };
    }
    let (width, height) = (width.max(CALL_AVATAR_MIN_SIZE), height.max(CALL_AVATAR_MIN_SIZE));
    let gap = (width.min(height) / 18.0).round().clamp(CALL_AVATAR_MIN_GAP, CALL_AVATAR_MAX_GAP);
    let best = (1..=count).fold(CALL_AVATAR_MIN_SIZE, |best, columns| {
        let rows = count.div_ceil(columns) as f64;
        let columns = columns as f64;
        let by_width = (width - gap * (columns - 1.0)) / columns;
        let by_height = (height - gap * (rows - 1.0)) / rows;
        best.max(CALL_AVATAR_MAX_SIZE.min(by_width).min(by_height).floor())
    });
    LayoutMetrics { avatar_size: best.clamp(CALL_AVATAR_MIN_SIZE, CALL_AVATAR_MAX_SIZE), gap }
}

/// Everybody in the call and everybody who rings, this person first.
fn participants_of(call: &Call, channel: &Channel) -> Vec<(Rc<User>, bool)> {
    let live = call_state().get_participants(channel.id);
    let mut seen: Vec<Id> = Vec::new();
    let ordered = users().current_user_id().into_iter()
        .chain(call.participants.iter().copied())
        .chain(live.iter().copied())
        .chain(channel.recipient_ids.iter().copied())
        .chain(call.ringing.iter().copied());
    let mut found = Vec::new();
    for id in ordered {
        let is_in_call = call.participants.contains(&id) || live.contains(&id);
        if seen.contains(&id) || !(is_in_call || call.ringing.contains(&id)) {
            continue;
        }
        let Some(user) = users().get_user(id) else { continue };
        seen.push(id);
        found.push((user, !is_in_call));
    }
    found
}

fn open_menu(event: &MouseEvent, user: Rc<User>, entry: Option<&VoiceParticipantAvatarEntry>, channel: &Channel) {
    event.prevent_default();
    event.stop_propagation();
    let Some(entry) = entry else {
        open_from_event(event, move |on_close| USER_CONTEXT_MENU.call(MenuFor { about: user.clone(), on_close }), Default::default());
        return;
    };
    let name = display_name(&user, channel.guild_id, Some(channel.id));
    open_voice_participant_menu(event, VoiceParticipantMenu {
        participant_name: if name.is_empty() { user.id.to_string().into() } else { name },
        user,
        guild: channel.guild_id,
        channel: Some(channel.id),
        connection: Some(entry.connection.clone()),
        surface: MenuSurface::CallAvatar,
        source: MenuSource::Participant,
        is_grouped_item: false,
        is_parent_grouped_item: false,
        group_contains_local_connection: false,
        device_group: None,
    });
}

#[component]
pub fn CallParticipantsRow(call: Rc<Call>, channel: Rc<Channel>, entries: Vec<VoiceParticipantAvatarEntry>, class_name: Option<Str>) -> Node {
    let row = use_ref(|| None::<HtmlElement>);
    let metrics = use_state(|| LayoutMetrics { avatar_size: CALL_AVATAR_DEFAULT_SIZE, gap: 12.0 });
    let participants = participants_of(&call, &channel);
    let count = participants.len();
    use_layout_effect(count, move || {
        let row = row.get()?;
        let measure = with!((row) move || {
            let rect = row.get_bounding_client_rect();
            let next = get_call_participant_layout_metrics(count, rect.width(), rect.height());
            if rx::untracked(|| metrics.get()) != next {
                metrics.set(next);
            }
        });
        measure();
        Some(ResizeWatch::new(&[&row], move |_| measure()))
    });
    let LayoutMetrics { avatar_size, gap } = metrics.get();
    if participants.is_empty() {
        return Node::Empty;
    }
    let row_style = style! {
        "--call-participant-avatar-size" => format!("{avatar_size}px"),
        "--call-participant-gap" => format!("{gap}px"),
        "--call-participant-ring-pulse-spread" => format!("{}px", (avatar_size * 0.18).round().max(8.0)),
    };
    let size = (avatar_size / app_rem_scale()).round() as u32;
    let guild = channel.guild_id;
    let people = participants.into_iter().map(|(user, is_ringing)| {
        let id = user.id;
        let entry = entries.iter().find(|entry| entry.user.id == user.id).cloned();
        let (speaking, muted, deafened) = entry.as_ref().map_or((false, false, false), |it| (it.speaking, it.self_mute, it.self_deaf));
        jsx! {
            <motion::Button type="button" key={id}
                className={cx![styles::callParticipant, is_ringing.then_some(styles::callParticipantRinging)]}
                onContextMenu={with!((user, channel) move |event: MouseEvent| open_menu(&event, user.clone(), entry.as_ref(), &channel))}
                aria-label={display_name(&user, guild, Some(channel.id))} layout={true}
                initial={target! { "opacity" => 0, "scale" => 0.75 }} animate={target! { "opacity" => 1, "scale" => 1 }}
                exit={target! { "opacity" => 0, "scale" => 0.1 }} transition={Transition::spring(520.0, 34.0).mass(0.6)}
                data-flx="channel.channel-view.dm-channel-view.call-participants-row.button.context-menu">
                <div className={styles::callParticipantAvatar} data-flx="channel.channel-view.dm-channel-view.call-participants-row.div">
                    <AvatarWithPresence user={user} size={size} speaking={speaking} muted={muted} deafened={deafened} guildId={guild} />
                </div>
            </motion::Button>
        }
    });
    jsx! {
        <div ref={row} className={cx![styles::callParticipantsRow, class_name]} style={row_style} role="group" aria-label={tr!("Call participants")}
            data-flx="channel.channel-view.dm-channel-view.call-participants-row.group">
            <AnimatePresence initial={false}>{people.collect::<Vec<_>>()}</AnimatePresence>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_the_row() {
        let metrics = |count, width, height| {
            let LayoutMetrics { avatar_size, gap } = get_call_participant_layout_metrics(count, width, height);
            (avatar_size, gap)
        };
        assert_eq!(metrics(0, 500.0, 200.0), (64.0, 12.0));
        assert_eq!(metrics(2, 500.0, 200.0), (88.0, 11.0));
        assert_eq!(metrics(4, 200.0, 100.0), (46.0, 8.0));
        assert_eq!(metrics(30, 100.0, 50.0), (40.0, 8.0));
    }
}
