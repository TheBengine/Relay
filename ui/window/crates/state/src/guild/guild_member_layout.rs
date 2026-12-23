// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildMemberLayout.ts

use host::synced::preferences::{GuildMemberLayoutSettings, GuildMemberViewMode as Sent};
use host::synced::{field, synced_field};
use rx::Obs;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuildMemberViewMode {
    #[default]
    Table,
    Grid,
}

#[derive(Default)]
pub struct GuildMemberLayoutStore {
    pub member_view_mode: Obs<GuildMemberViewMode>,
}

impl GuildMemberLayoutStore {
    pub fn get_view_mode(&self) -> GuildMemberViewMode {
        self.member_view_mode.get()
    }
}

fn to_message(store: &GuildMemberLayoutStore) -> GuildMemberLayoutSettings {
    let mode = match store.member_view_mode.get() {
        GuildMemberViewMode::Table => Sent::TABLE,
        GuildMemberViewMode::Grid => Sent::GRID,
    };
    GuildMemberLayoutSettings { mode, ..Default::default() }
}

fn apply_message(store: &GuildMemberLayoutStore, message: &GuildMemberLayoutSettings) {
    match message.mode {
        Sent::TABLE => store.member_view_mode.set(GuildMemberViewMode::Table),
        Sent::GRID => store.member_view_mode.set(GuildMemberViewMode::Grid),
        _ => (),
    }
}

pub fn start() {
    synced_field(field::GUILD_MEMBER_LAYOUT, guild_member_layout(), to_message, apply_message).start();
}

rx::store!(pub fn guild_member_layout() -> GuildMemberLayoutStore = GuildMemberLayoutStore::default(););
