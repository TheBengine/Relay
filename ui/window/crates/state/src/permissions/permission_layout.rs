// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/state/PermissionLayout.ts

use host::synced::preferences::{PermissionGridMode as SentGrid, PermissionLayoutMode as SentLayout, PermissionLayoutSettings};
use host::synced::{field, synced_field};
use rx::Obs;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PermissionLayoutMode {
    #[default]
    Comfy,
    Dense,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PermissionGridMode {
    #[default]
    Single,
    Grid,
}

#[derive(Default)]
pub struct PermissionLayoutStore {
    pub layout_mode: Obs<PermissionLayoutMode>,
    pub grid_mode: Obs<PermissionGridMode>,
}

impl PermissionLayoutStore {
    pub fn is_comfy(&self) -> bool {
        self.layout_mode.get() == PermissionLayoutMode::Comfy
    }

    pub fn is_dense(&self) -> bool {
        self.layout_mode.get() == PermissionLayoutMode::Dense
    }

    pub fn is_grid(&self) -> bool {
        self.grid_mode.get() == PermissionGridMode::Grid
    }

    pub fn toggle_layout_mode(&self) {
        self.layout_mode.set(if self.is_comfy() { PermissionLayoutMode::Dense } else { PermissionLayoutMode::Comfy });
    }

    pub fn toggle_grid_mode(&self) {
        self.grid_mode.set(if self.is_grid() { PermissionGridMode::Single } else { PermissionGridMode::Grid });
    }
}

fn to_message(store: &PermissionLayoutStore) -> PermissionLayoutSettings {
    PermissionLayoutSettings {
        layout: if store.is_comfy() { SentLayout::COMFY } else { SentLayout::DENSE },
        grid: if store.is_grid() { SentGrid::GRID } else { SentGrid::SINGLE },
        ..Default::default()
    }
}

fn apply_message(store: &PermissionLayoutStore, message: &PermissionLayoutSettings) {
    match message.layout {
        SentLayout::COMFY => store.layout_mode.set(PermissionLayoutMode::Comfy),
        SentLayout::DENSE => store.layout_mode.set(PermissionLayoutMode::Dense),
        _ => (),
    }
    match message.grid {
        SentGrid::SINGLE => store.grid_mode.set(PermissionGridMode::Single),
        SentGrid::GRID => store.grid_mode.set(PermissionGridMode::Grid),
        _ => (),
    }
}

pub fn start() {
    synced_field(field::PERMISSION_LAYOUT, permission_layout(), to_message, apply_message).start();
}

rx::store!(pub fn permission_layout() -> PermissionLayoutStore = PermissionLayoutStore::default(););
