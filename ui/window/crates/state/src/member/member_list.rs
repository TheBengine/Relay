// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberList.ts

use base::Id;
use host::log::Logger;
use host::storage::app;
use host::synced::{field, preferences, synced_field};
use rx::{Obs, ObsSet};
use serde_json::Value;
use std::collections::BTreeMap;

static LOGGER: Logger = Logger::new("MemberList");
const DEFAULT_HIDDEN_CHANNEL_MEMBER_LIST_STORAGE_KEY: &str = "member_list_default_hidden_channel_overrides";

pub struct MemberListStore {
    is_members_open: Obs<bool>,
    /// What the window opens with when nothing is stored: a wide one shows the members.
    initially_open: bool,
    default_hidden_channel_members_open: ObsSet<Id>,
}

rx::store!(pub fn member_list() -> MemberListStore = {
    let width = view::dom::window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or(0.0);
    let store = MemberListStore {
        is_members_open: Obs::new(width >= 1024.0),
        initially_open: width >= 1024.0,
        default_hidden_channel_members_open: ObsSet::new(),
    };
    store.reload_default_hidden_channel_state();
    store
};);

impl MemberListStore {
    pub fn is_members_open(&self) -> bool {
        self.is_members_open.get()
    }

    pub fn toggle_members(&self) {
        let open = !self.is_members_open.get_untracked();
        self.is_members_open.set(open);
        LOGGER.debug(format!("Toggled members list: {open}"));
    }

    /// `channel_id` counts where the members of a channel are hidden until somebody asks for them.
    pub fn is_members_visible(&self, channel_id: Option<Id>, default_hidden_for_channel: bool) -> bool {
        self.is_members_open.get() && (!default_hidden_for_channel || self.is_default_hidden_channel_members_open(channel_id))
    }

    pub fn is_default_hidden_channel_members_open(&self, channel_id: Option<Id>) -> bool {
        channel_id.is_some_and(|id| self.default_hidden_channel_members_open.contains(&id))
    }

    pub fn toggle_default_hidden_channel_members(&self, channel_id: Option<Id>) {
        let Some(id) = channel_id else { return };
        let open = !self.default_hidden_channel_members_open.contains(&id);
        if open {
            self.default_hidden_channel_members_open.insert(id);
        } else {
            self.default_hidden_channel_members_open.remove(&id);
        }
        let all: BTreeMap<String, bool> =
            self.default_hidden_channel_members_open.values().into_iter().map(|id| (id.to_string(), true)).collect();
        app().set_json(DEFAULT_HIDDEN_CHANNEL_MEMBER_LIST_STORAGE_KEY, &all);
        LOGGER.debug(format!("Toggled default-hidden channel members list: channel={id}, open={open}"));
    }

    fn reload_default_hidden_channel_state(&self) {
        let stored: Option<Value> = app().get_json(DEFAULT_HIDDEN_CHANNEL_MEMBER_LIST_STORAGE_KEY);
        let stored = stored.as_ref().and_then(Value::as_object);
        let open = stored.into_iter().flatten().filter(|(_, open)| **open == Value::Bool(true));
        self.default_hidden_channel_members_open.replace(open.filter_map(|(id, _)| Id::parse(id)));
    }
}

pub fn start() {
    synced_field(
        field::MEMBER_LIST,
        member_list(),
        |store| {
            let open = store.is_members_open.get();
            preferences::MemberListState { members_open: (open != store.initially_open).then_some(open), ..Default::default() }
        },
        |store, message| {
            if let Some(open) = message.members_open {
                store.is_members_open.set(open);
            }
        },
    )
    .start();
    app().on_scope_change(|_| member_list().reload_default_hidden_channel_state()).forever();
}
