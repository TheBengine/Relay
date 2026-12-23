// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/ExpressionPicker.ts

use crate::component_bus::ExpressionTab;
use base::Id;
use host::account_work::{self, Phase};
use rx::Obs;

/// Whether the window with emojis, GIFs, media and stickers is open, for which channel and on which page.
pub struct ExpressionPickerStore {
    is_open: Obs<bool>,
    selected_tab: Obs<ExpressionTab>,
    channel_id: Obs<Option<Id>>,
}

rx::store! {
    pub fn expression_picker() -> ExpressionPickerStore = ExpressionPickerStore {
        is_open: Obs::new(false),
        selected_tab: Obs::new(ExpressionTab::Emojis),
        channel_id: Obs::new(None),
    };
}

impl ExpressionPickerStore {
    pub fn is_open(&self) -> bool {
        self.is_open.get()
    }
    pub fn selected_tab(&self) -> ExpressionTab {
        self.selected_tab.get()
    }
    pub fn channel_id(&self) -> Option<Id> {
        self.channel_id.get()
    }

    /// On the page of the last time, if none is named.
    pub fn open(&self, channel_id: Id, tab: Option<ExpressionTab>) {
        rx::batch(|| {
            self.is_open.set(true);
            self.selected_tab.set(tab.unwrap_or(self.selected_tab.get_untracked()));
            self.channel_id.set(Some(channel_id));
        });
    }

    pub fn close(&self) {
        self.is_open.set(false);
    }

    pub fn toggle(&self, channel_id: Id, tab: ExpressionTab) {
        let same = self.selected_tab.get_untracked() == tab && self.channel_id.get_untracked() == Some(channel_id);
        if self.is_open.get_untracked() && same {
            self.close();
        } else {
            self.open(channel_id, Some(tab));
        }
    }

    pub fn set_tab(&self, tab: ExpressionTab) {
        self.selected_tab.set(tab);
    }
}

pub fn start() {
    std::mem::forget(account_work::on_transition(|phase, _| {
        if phase == Phase::Suspend {
            expression_picker().close();
        }
    }));
}
