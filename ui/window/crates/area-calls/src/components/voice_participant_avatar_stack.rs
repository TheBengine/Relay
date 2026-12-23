// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceParticipantAvatarList.tsx (VoiceParticipantSpeakingAvatarStack)

use super::voice_participant_avatar_entries::{display_name, open_entry_menu, VoiceParticipantAvatarEntry};
use crate::awaiting::with_user_popout;
use base::{tr, Id};
use css::VoiceParticipantAvatarList as styles;
use shared::avatar_stack::AvatarStack;
use shared::avatar_with_presence::AvatarWithPresence;
use std::rc::Rc;
use ::state::User;
use ui_base::floating::Placement;
use ui_base::popover::{Popout, PopoutRender};
use view::prelude::*;

#[component]
fn VoiceParticipantPopoutRow(entry: VoiceParticipantAvatarEntry, guild: Option<Id>, channel: Option<Id>) -> Node {
    let name = display_name(&entry.user, guild, channel);
    let user = entry.user.id;
    let row = jsx! {
        <div className={styles::popoutRow} role="button" tabIndex={0}
            onContextMenu={with!((entry) move |e: MouseEvent| open_entry_menu(&e, &entry, guild, channel))}
            aria-label={tr!("View profile for {displayName}", displayName = &name)}
            data-flx="voice.voice-participant-avatar-list.voice-participant-popout-row.popout-row.context-menu">
            <div className={styles::popoutRowAvatar} data-flx="voice.voice-participant-avatar-list.voice-participant-popout-row.popout-row-avatar">
                <AvatarWithPresence user={entry.user} size={24} speaking={entry.speaking} muted={entry.self_mute} deafened={entry.self_deaf}
                    guildId={guild} />
            </div>
            <span className={styles::popoutRowName} data-flx="voice.voice-participant-avatar-list.voice-participant-popout-row.popout-row-name">
                {name}
            </span>
        </div>
    };
    with_user_popout(user, guild, "left-start", None, row)
}

/// One of each person; the connection they speak on, if they do.
fn deduplicate_entries_by_user(entries: Vec<VoiceParticipantAvatarEntry>) -> Vec<VoiceParticipantAvatarEntry> {
    let mut kept: Vec<VoiceParticipantAvatarEntry> = Vec::new();
    for entry in entries {
        match kept.iter_mut().find(|other| other.user.id == entry.user.id) {
            None => kept.push(entry),
            Some(other) if entry.speaking && !other.speaking => *other = entry,
            Some(_) => {}
        }
    }
    kept
}

/// The people of a call beside each other, a ring around those who speak. `entries` come sorted.
#[component]
pub fn VoiceParticipantSpeakingAvatarStack(
    entries: Vec<VoiceParticipantAvatarEntry>,
    guild: Option<Id>,
    channel: Option<Id>,
    #[default(24)] size: u32,
    #[default(5)] max_visible: usize,
    class_name: Option<Str>,
    deduplicate_users: bool,
) -> Node {
    let entries = Rc::new(if deduplicate_users { deduplicate_entries_by_user(entries) } else { entries });
    let users: Vec<_> = entries.iter().map(|entry| entry.user.clone()).collect();
    // `AvatarStack` gives the person and not the place; of somebody there twice the first entry stands for both.
    let find = |entries: &Rc<Vec<VoiceParticipantAvatarEntry>>, user: &User| entries.iter().find(|entry| entry.user.id == user.id).cloned();
    let open_menu = Callback::new(with!((entries) move |(event, user): (MouseEvent, Rc<User>)| {
        event.prevent_default();
        event.stop_propagation();
        if let Some(entry) = find(&entries, &user) {
            open_entry_menu(&event, &entry, guild, channel);
        }
    }));
    let render = Callback::new(with!((entries) move |(user, size): (Rc<User>, u32)| {
        let Some(entry) = find(&entries, &user) else { return Node::Empty };
        jsx! {
            <div className={cx![styles::stackAvatar, entry.speaking.then_some(styles::stackAvatarSpeaking)]}
                data-speaking={if entry.speaking { "true" } else { "false" }}
                data-flx="voice.voice-participant-avatar-list.render-avatar.stack-avatar">
                <AvatarWithPresence user={user} size={size} speaking={entry.speaking} muted={entry.self_mute} deafened={entry.self_deaf} guildId={guild} />
            </div>
        }
    }));
    let remaining = entries.len().saturating_sub(max_visible);
    let more = if remaining == 0 {
        Node::Empty
    } else {
        let list = with!((entries) move |_: PopoutRender| jsx! {
            <div className={styles::popoutContainer} data-flx="voice.voice-participant-avatar-list.remaining-content.popout-container">
                <div className={styles::popoutList} role="group" aria-label={tr!("Voice participants")}
                    data-flx="voice.voice-participant-avatar-list.remaining-content.popout-list">
                    {entries.iter().map(|entry| jsx! {
                        <VoiceParticipantPopoutRow key={entry.key()} entry={entry.clone()} guild={guild} channel={channel} />
                    }).collect::<Vec<_>>()}
                </div>
            </div>
        });
        jsx! {
            <Popout render={list} position={Placement::TOP_START} hoverDelay={200} hoverCloseDelay={200}>
                <div className={styles::remainingCount} data-flx="voice.voice-participant-avatar-list.remaining-content.remaining-count">
                    {format!("+{}", base::numbers::number(remaining as f64))}
                </div>
            </Popout>
        }
    };
    jsx! {
        <AvatarStack users={users} size={size} maxVisible={max_visible} overlap={0.0} className={class_name} guildId={guild} channelId={channel}
            renderAvatar={render} remainingContent={more} onUserContextMenu={open_menu} />
    }
}
