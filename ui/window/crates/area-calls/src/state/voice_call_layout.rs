// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/VoiceCallLayout.ts and commands/VoiceCallLayoutCommands.ts

use base::Str;
use host::storage::app;
use rx::{batch, Obs};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LayoutMode {
    #[default]
    Grid,
    Focus,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PinnedSource {
    Camera,
    ScreenShare,
}

const FOCUS_MEMBERS_ROW_STORAGE_KEY: &str = "voice_focus_members_row";

pub struct VoiceCallLayout {
    layout_mode: Obs<LayoutMode>,
    pinned_participant_identity: Obs<Option<Str>>,
    pinned_participant_source: Obs<Option<PinnedSource>>,
    focus_members_row_visible: Obs<bool>,
    focus_members_row_height: Obs<Option<f64>>,
}

impl VoiceCallLayout {
    fn new() -> Self {
        let store = Self {
            layout_mode: Obs::default(),
            pinned_participant_identity: Obs::default(),
            pinned_participant_source: Obs::default(),
            focus_members_row_visible: Obs::new(true),
            focus_members_row_height: Obs::default(),
        };
        store.reload();
        store
    }
    fn reload(&self) {
        let stored = app().get_json::<Value>(FOCUS_MEMBERS_ROW_STORAGE_KEY).unwrap_or_default();
        batch(|| {
            self.focus_members_row_visible.set(stored.get("visible").and_then(Value::as_bool).unwrap_or(true));
            self.focus_members_row_height.set(stored.get("height").and_then(Value::as_f64).filter(|height| *height > 0.0));
        });
    }

    pub fn layout_mode(&self) -> LayoutMode {
        self.layout_mode.get()
    }
    pub fn pinned_participant_identity(&self) -> Option<Str> {
        self.pinned_participant_identity.get()
    }
    pub fn pinned_participant_source(&self) -> Option<PinnedSource> {
        self.pinned_participant_source.get()
    }
    pub fn focus_members_row_visible(&self) -> bool {
        self.focus_members_row_visible.get()
    }
    pub fn focus_members_row_height(&self) -> Option<f64> {
        self.focus_members_row_height.get()
    }

    pub fn set_layout_mode(&self, mode: LayoutMode) {
        match mode {
            LayoutMode::Grid => self.set_pinned_participant(None, None),
            LayoutMode::Focus => self.layout_mode.set(mode),
        }
    }
    pub fn set_pinned_participant(&self, identity: Option<Str>, source: Option<PinnedSource>) {
        batch(|| {
            self.pinned_participant_source.set(source.filter(|_| identity.is_some()));
            self.layout_mode.set(if identity.is_some() { LayoutMode::Focus } else { LayoutMode::Grid });
            self.pinned_participant_identity.set(identity);
        });
    }
    pub fn toggle_focus_members_row_visible(&self) {
        self.focus_members_row_visible.set(!self.focus_members_row_visible.get_untracked());
        self.persist_focus_members_row();
    }
    pub fn set_focus_members_row_height(&self, height: Option<f64>) {
        self.focus_members_row_height.set(height);
        self.persist_focus_members_row();
    }
    pub fn reset(&self) {
        self.set_pinned_participant(None, None);
    }
    fn persist_focus_members_row(&self) {
        app().set_json(
            FOCUS_MEMBERS_ROW_STORAGE_KEY,
            &json!({ "visible": self.focus_members_row_visible.get_untracked(), "height": self.focus_members_row_height.get_untracked() }),
        );
    }
}

rx::store!(pub fn voice_call_layout() -> VoiceCallLayout = VoiceCallLayout::new(););

pub fn start() {
    app().on_scope_change(|_| voice_call_layout().reload()).forever();
}
