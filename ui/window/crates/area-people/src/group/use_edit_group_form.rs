// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/useEditGroupForm.tsx

// Choosing a picture (which files, how large, cutting it) belongs to P11: `slots::CHOOSE_IMAGE`.

use super::group_requests::{form_work, toast_success};
use base::{tr, Id};
use host::http::Error;
use serde_json::{json, Map, Value};
use state::channel::channel_commands;
use state::slots::{self, ChooseImage};
use state::user::avatar_utils;
use state::{channels, users, Channel};
use std::rc::Rc;
use ui::components::form::{use_form, use_remote_form_reset, FormHandle};
use view::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub struct FormInputs {
    pub name: String,
    pub nsfw: bool,
}

/// The picture that is chosen but not sent yet.
#[derive(Clone, PartialEq, Default, Debug)]
enum Icon {
    #[default]
    Unchanged,
    Cleared,
    Chosen(Str),
}

pub struct EditGroupForm {
    pub channel: Option<Rc<Channel>>,
    pub form: FormHandle<FormInputs>,
    pub is_owner: bool,
    pub preview_icon_url: Option<Str>,
    pub icon_presentable: Option<Str>,
    pub open_icon_upload: Callback,
    pub clear_icon: Callback,
    pub submit: Callback,
}

/// Only what changed; an empty name takes the name away.
fn changes(data: &FormInputs, icon: &Icon, is_owner: bool, was_nsfw: bool) -> Value {
    let mut changed = Map::new();
    changed.insert("name".into(), if data.name.trim().is_empty() { Value::Null } else { json!(data.name) });
    if is_owner && data.nsfw != was_nsfw {
        changed.insert("nsfw".into(), json!(data.nsfw));
    }
    match icon {
        Icon::Unchanged => {}
        Icon::Cleared => drop(changed.insert("icon".into(), Value::Null)),
        Icon::Chosen(picture) => drop(changed.insert("icon".into(), json!(&**picture))),
    }
    Value::Object(changed)
}

pub fn use_edit_group_form(channel_id: Id, on_done: impl Fn() + Clone + 'static) -> EditGroupForm {
    let channel = channels().get_channel(channel_id);
    let is_owner = channel.as_ref().is_some_and(|channel| channel.owner_id == users().current_user_id());
    let icon = use_state(Icon::default);
    let of = |channel: &Channel| FormInputs { name: channel.name.clone().unwrap_or_default().to_string(), nsfw: channel.nsfw };
    let remote = channel.as_deref().map(of);
    let form = use_form(|| remote.clone().unwrap_or(FormInputs { name: String::new(), nsfw: false }));
    let is_dirty = form.is_dirty() || icon.get() != Icon::Unchanged;
    let reset = use_remote_form_reset(form, channel_id, remote, Some(is_dirty), FormInputs::clone, move |_, _| icon.set(Icon::Unchanged));

    let open_icon_upload = Callback::new(move |()| {
        slots::CHOOSE_IMAGE.call(ChooseImage {
            policy: "guild_icon",
            crop: "channel_icon",
            title: tr!("Change icon"),
            animated: false,
            on_done: Callback::new(move |picture: Str| {
                icon.set(Icon::Chosen(picture));
                form.clear_error("icon");
            }),
        });
    });
    let was_nsfw = channel.as_ref().is_some_and(|channel| channel.nsfw);
    let submit = form.submit(move |data: FormInputs| {
        let changed = changes(&data, &icon.get(), is_owner, was_nsfw);
        let (reset, on_done) = (reset.clone(), on_done.clone());
        form_work(form, "name", &["name", "nsfw", "icon"], async move {
            let now = channel_commands::update(channel_id, &changed).await?;
            let name = now.name.value().map(|name| &**name).filter(|name| !name.is_empty()).map_or(data.name, str::to_owned);
            reset.commit_remote_values.call(FormInputs { name, nsfw: now.nsfw.or(data.nsfw) });
            toast_success(tr!("Group updated"));
            on_done();
            Ok::<(), Error>(())
        })
    });
    let preview_icon_url = match icon.get() {
        Icon::Chosen(picture) => Some(picture),
        _ => None,
    };
    let own = channel.as_ref().filter(|_| icon.get() == Icon::Unchanged).and_then(|channel| {
        channel.icon.as_deref().map(|icon| avatar_utils::get_channel_icon_url(channel.id, Some(icon), None, false))
    });
    EditGroupForm {
        channel,
        form,
        is_owner,
        icon_presentable: preview_icon_url.clone().or(own).filter(|url| !url.is_empty()),
        preview_icon_url,
        open_icon_upload,
        clear_icon: Callback::new(move |()| icon.set(Icon::Cleared)),
        submit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_what_changed() {
        let data = |name: &str, nsfw| FormInputs { name: name.into(), nsfw };
        assert_eq!(changes(&data(" ", true), &Icon::Unchanged, false, false), json!({ "name": null }));
        assert_eq!(changes(&data("Crew ", true), &Icon::Cleared, true, false), json!({ "name": "Crew ", "nsfw": true, "icon": null }));
        assert_eq!(changes(&data("a", true), &Icon::Chosen("data:x".into()), true, true), json!({ "name": "a", "icon": "data:x" }));
    }
}
