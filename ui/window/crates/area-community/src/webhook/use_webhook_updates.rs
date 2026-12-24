// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/webhook/hooks/useWebhookUpdates.tsx. Pictures are left out: Relay's webhooks have none.

use crate::said;
use base::{tr, Id};
use state::guild::webhook_commands::{self, UpdateWebhookParams};
use state::guild::webhooks::Webhook;
use std::rc::Rc;
use ui::commands::toast_commands;
use ui::components::form::push_api_error_modal;
use ui::state::unsaved_changes::TabData;
use ui::state::{unsaved_changes, ToastProps, ToastType};
use view::prelude::*;

#[derive(Clone, PartialEq, Default, Debug)]
pub struct WebhookPatch {
    pub name: Option<Str>,
    pub channel: Option<Id>,
}

pub struct WebhookUpdates {
    pub on_update: Callback<(Id, WebhookPatch)>,
    /// Counts up when the lists should show what is saved again.
    pub form_version: u32,
    /// The unfolded ones. Here and not in the list, which goes while they are fetched again after a save.
    pub expanded: State<Vec<Id>>,
}

/// Puts `patch` on what was changed before; a webhook that is as it was saved is taken out.
fn merge(updates: &mut Vec<(Id, WebhookPatch)>, id: Id, patch: WebhookPatch, original: Option<&Webhook>) {
    let place = updates.iter().position(|(known, _)| *known == id);
    let before = place.map(|place| updates[place].1.clone()).unwrap_or_default();
    let merged = WebhookPatch { name: patch.name.or(before.name), channel: patch.channel.or(before.channel) };
    let changed = original.is_none_or(|original| {
        merged.name.as_ref().is_some_and(|name| *name != original.name) || merged.channel.is_some_and(|channel| channel != original.channel_id)
    });
    match place {
        Some(place) if changed => updates[place].1 = merged,
        Some(place) => drop(updates.remove(place)),
        None if changed => updates.push((id, merged)),
        None => {}
    }
}

pub fn use_webhook_updates(tab: &'static str, can_manage: bool, originals: Vec<Rc<Webhook>>) -> WebhookUpdates {
    let updates = use_state(Vec::<(Id, WebhookPatch)>::new);
    let expanded = use_state(Vec::new);
    let is_saving = use_state(|| false);
    let form_version = use_state(|| 0u32);
    let has_changes = updates.with(|updates| !updates.is_empty());
    use_effect(has_changes, move || unsaved_changes().set_unsaved_changes(tab, has_changes));
    let reset = move || {
        updates.set(Vec::new());
        form_version.update(|version| *version += 1);
    };
    let save = move || {
        if !can_manage {
            return;
        }
        let changed = rx::untracked(|| updates.get());
        is_saving.set(true);
        view::spawn(async move {
            let mut moved = Ok(());
            for (id, channel) in changed.iter().filter_map(|(id, patch)| Some((*id, patch.channel?))) {
                if let Err(error) = webhook_commands::move_webhook(id, channel).await {
                    moved = Err(error);
                    break;
                }
            }
            match moved {
                Err(error) => push_api_error_modal(&error, None),
                Ok(()) => {
                    let named = changed.into_iter().filter(|(_, patch)| patch.name.is_some());
                    let named: Vec<_> = named.map(|(id, patch)| UpdateWebhookParams { webhook_id: id, name: patch.name, avatar: None }).collect();
                    if !named.is_empty() {
                        webhook_commands::update_webhooks(named).await;
                    }
                    reset();
                    toast_commands::create_toast(ToastProps::new(ToastType::Success, said(tr!("Webhooks updated"))));
                }
            }
            is_saving.set(false);
        });
    };
    let saving = is_saving.get();
    use_effect((saving, can_manage), move || {
        let data =
            TabData { on_reset: Some(Callback::new(move |()| reset())), on_save: Some(Callback::new(move |()| save())), is_submitting: saving, ..Default::default() };
        unsaved_changes().set_tab_data(tab, data);
    });
    let on_update = Callback::new(move |(id, patch): (Id, WebhookPatch)| {
        let original = originals.iter().find(|webhook| webhook.id == id);
        updates.update(|updates| merge(updates, id, patch, original.map(Rc::as_ref)));
    });
    WebhookUpdates { on_update, form_version: form_version.get(), expanded }
}
