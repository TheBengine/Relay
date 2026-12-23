// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/VoiceParticipantMenuItems.tsx

use crate::state::participant_volume::{entrance_sound_listener_prefs, participant_volume};
use base::{tr, Id};
use ::state::slots::{UserMenuItem, UserMenuItemKind as Kind};
use ui::action_menu::{CheckboxItem, MenuItemSlider, SubMenu};
use view::prelude::*;

#[component]
fn ParticipantVolumeSlider(user: Id) -> Node {
    jsx! {
        <MenuItemSlider label={tr!("User volume")} value={participant_volume().volume(user)} minValue={0.0} maxValue={200.0}
            onChange={move |percent: f64| participant_volume().set_volume(user, percent)} />
    }
}

#[component]
fn LocalMuteParticipantMenuItem(user: Id) -> Node {
    jsx! {
        <CheckboxItem checked={participant_volume().is_muted(user)} onCheckedChange={move |on: bool| participant_volume().set_muted(user, on)}>
            {tr!("Mute")}
        </CheckboxItem>
    }
}

#[component]
fn EntranceSoundListenerSubmenu(user: Id) -> Node {
    let list = move |()| {
        let prefs = entrance_sound_listener_prefs();
        jsx! {
            <>
                <CheckboxItem checked={prefs.is_muted(user)} onCheckedChange={move |on: bool| prefs.set_muted(user, on)}>
                    {tr!("Mute entrance sound")}
                </CheckboxItem>
                <MenuItemSlider label={tr!("Entrance sound volume")} value={prefs.volume(user)} minValue={0.0} maxValue={200.0}
                    onChange={move |percent: f64| prefs.set_volume(user, percent)} />
            </>
        }
    };
    jsx! { <SubMenu label={tr!("Entrance sound")} render={list} /> }
}

/// What the menus of a person outside the call have about their voice.
pub fn voice_participant_menu_item(asked: UserMenuItem) -> Node {
    let user = asked.user.id;
    match asked.kind {
        Kind::ParticipantVolumeSlider => jsx! { <ParticipantVolumeSlider user={user} /> },
        Kind::LocalMuteParticipant => jsx! { <LocalMuteParticipantMenuItem user={user} /> },
        Kind::EntranceSoundListener => jsx! { <EntranceSoundListenerSubmenu user={user} /> },
        _ => Node::Empty,
    }
}
