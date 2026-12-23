// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/modals/SquadsModal.tsx

use crate::relay::components::relay_controls::{FieldError, Note};
use base::Id;
use css::RelaySettings as styles;
use host::relay::{self, RelayError};
use serde::Deserialize;
use serde_json::{json, Value};
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Person {
    user_id: Str,
    name: Str,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Squad {
    name: Str,
    members: Vec<Person>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct SquadList {
    squads: Vec<Squad>,
    #[serde(default)]
    person: Option<Person>,
    max_name: u32,
}

/// What the dialog keeps, handed to each part of it.
#[derive(Clone, Copy)]
struct Shown {
    user: Option<Id>,
    list: State<Option<SquadList>>,
    error: State<Option<RelayError>>,
    /// The squad being renamed, and the new name.
    renaming: State<Option<(Str, Str)>>,
}
impl Shown {
    fn reload(self) {
        view::spawn(async move {
            match relay::invoke("squads.list", &json!({"user_id": self.user})).await {
                Ok(list) => self.list.set(Some(list)),
                Err(refused) => self.error.set(Some(refused)),
            }
        });
    }

    fn run(self, method: &'static str, params: Value, then: impl FnOnce() + 'static) {
        self.error.set(None);
        view::spawn(async move {
            match relay::invoke::<Value>(method, &params).await {
                Ok(_) => {
                    self.reload();
                    then();
                }
                Err(refused) => self.error.set(Some(refused)),
            }
        });
    }
}

/// Named whisper groups, saved on this PC per community. With `user`, that person's choices stand first.
#[component]
pub fn SquadsModal(user: Option<Id>) -> Node {
    let shown = Shown { user, list: use_state(|| None), error: use_state(|| None), renaming: use_state(|| None) };
    let new_name = use_state(Str::default);
    use_effect(user, move || shown.reload());
    let list = shown.list.get();
    let squads = list.as_ref().map_or(&[][..], |list| &list.squads);
    let person = list.as_ref().and_then(|list| list.person.as_ref()).filter(|_| !squads.is_empty());
    let max_name = list.as_ref().map_or(32, |list| list.max_name);
    let create = move || {
        let params = json!({"name": new_name.get(), "user_id": user});
        shown.run("squads.create", params, move || new_name.set(Str::default()));
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="relay.squads.root">
            <modal::Header title={jsx! { <Trans>"Squads"</Trans> }} />
            <modal::Content>
                <modal::ContentLayout>
                    <div className={styles::stack}>
                        <Note><Trans>"Saved on this PC for this community. Add people from their voice menu. A whisper reaches only squad members who are in voice."</Trans></Note>
                        {person.map(|person| jsx! {
                            <div className={styles::card} data-flx="relay.squads.person">
                                <div className={styles::cardTitle}>{person.name.clone()}</div>
                                <div className={styles::row}>{squads.iter().map(|squad| membership(shown, squad, person)).collect::<Vec<_>>()}</div>
                            </div>
                        })}
                        <div className={styles::row}>
                            <Input value={new_name.get()} maxLength={max_name} placeholder="New squad name"
                                onChange={move |event: AnyEvent| new_name.set(event.value().into())} />
                            <Button small variant={ButtonVariant::Secondary} onClick={create}><Trans>"Create"</Trans></Button>
                        </div>
                        <FieldError error={shown.error.get()} />
                        <div className={styles::list}>{squads.iter().map(|one| squad(shown, one, max_name)).collect::<Vec<_>>()}</div>
                    </div>
                </modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}

fn membership(shown: Shown, squad: &Squad, person: &Person) -> Node {
    let name = squad.name.clone();
    let member = squad.members.iter().any(|member| member.user_id == person.user_id);
    let (method, variant, label) = if member {
        ("squads.remove", ButtonVariant::Secondary, format!("Remove from {name}"))
    } else {
        ("squads.add", ButtonVariant::Primary, format!("Add to {name}"))
    };
    let params = json!({"name": name, "user_id": person.user_id});
    jsx! { <Button key={name} small variant={variant} onClick={move || shown.run(method, params.clone(), || ())}>{label}</Button> }
}

fn squad(shown: Shown, squad: &Squad, max_name: u32) -> Node {
    let name = squad.name.clone();
    let renaming = shown.renaming.get().filter(|(from, _)| *from == name).map(|(_, draft)| draft);
    let header = match renaming {
        Some(draft) => {
            let params = json!({"from": name, "to": draft});
            jsx! {
                <>
                    <Input value={draft} maxLength={max_name}
                        onChange={with!((name) move |event: AnyEvent| shown.renaming.set(Some((name.clone(), event.value().into()))))} />
                    <Button small onClick={move || shown.run("squads.rename", params.clone(), move || shown.renaming.set(None))}><Trans>"Save"</Trans></Button>
                </>
            }
        }
        None => jsx! {
            <>
                <span className={styles::cardTitle}>{name.clone()}</span>
                <Button small variant={ButtonVariant::Secondary}
                    onClick={with!((name) move || shown.renaming.set(Some((name.clone(), name.clone()))))}><Trans>"Rename"</Trans></Button>
                <Button small variant={ButtonVariant::Danger}
                    onClick={with!((name) move || shown.run("squads.delete", json!({"name": name}), || ()))}><Trans>"Delete"</Trans></Button>
            </>
        },
    };
    let members = squad.members.iter().map(|member| {
        let params = json!({"name": name, "user_id": member.user_id});
        jsx! {
            <div key={member.user_id.clone()} className={styles::listRow}>
                <span className={styles::listRowMain}>{member.name.clone()}</span>
                <Button small variant={ButtonVariant::Secondary} onClick={move || shown.run("squads.remove", params.clone(), || ())}><Trans>"Remove"</Trans></Button>
            </div>
        }
    });
    let members = members.collect::<Vec<_>>();
    jsx! {
        <div key={name} className={styles::card} data-flx="relay.squads.squad">
            <div className={styles::cardHeader}>{header}</div>
            {members.is_empty().then(|| jsx! { <Note><Trans>"No members yet."</Trans></Note> })}
            {members}
        </div>
    }
}
