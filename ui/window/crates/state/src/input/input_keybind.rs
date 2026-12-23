// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/InputKeybind.ts

#[derive(Default)]
pub struct InputKeybindStore {}

rx::store!(pub fn input_keybind() -> InputKeybindStore = InputKeybindStore::default(););
