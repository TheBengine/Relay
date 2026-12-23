// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/AccessCheckSection.tsx

//! "Check access", at the end of a channel's permissions: what one person can do in it, and why.

use crate::relay::components::relay_controls::{choice, said, ChoiceRow, FieldError, Note};
use base::Id;
use css::RelaySettings as styles;
use host::relay::{self, RelayError};
use serde::Deserialize;
use serde_json::json;
use std::cell::Cell;
use std::rc::Rc;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[derive(Debug, PartialEq, Deserialize)]
struct Person {
    id: Str,
    name: Str,
}
#[derive(Debug, PartialEq, Deserialize)]
struct Line {
    label: Str,
    allowed: bool,
    why: Str,
}
#[derive(Debug, PartialEq, Deserialize)]
struct Found {
    headline: Str,
    lines: Vec<Line>,
    notes: Vec<Str>,
}
#[derive(Debug, PartialEq, Deserialize)]
struct Check {
    people: Vec<Person>,
    result: Option<Found>,
}

#[component]
pub fn AccessCheckSection(channel: Id) -> Node {
    let people = use_state(|| None::<Rc<Check>>);
    let person = use_state(Str::default);
    let answer = use_state(|| None::<Rc<Check>>);
    let asking = use_state(|| false);
    let error = use_state(|| None::<RelayError>);
    let again = use_state(|| 0u32);
    use_effect(channel, move || view::spawn(async move {
        match relay::invoke::<Check>("access.check", &json!({"channel_id": channel})).await {
            Ok(check) => people.set(Some(Rc::new(check))),
            Err(refused) => error.set(Some(refused)),
        }
    }));
    use_effect((channel, person.get(), again.get()), move || {
        let live = Rc::new(Cell::new(true));
        answer.set(None);
        error.set(None);
        let user = person.get();
        asking.set(!user.is_empty());
        if !user.is_empty() {
            view::spawn(with!((live) async move {
                let check = relay::invoke::<Check>("access.check", &json!({"channel_id": channel, "user_id": user})).await;
                if !live.get() {
                    return;
                }
                match check {
                    Ok(check) => answer.set(Some(Rc::new(check))),
                    Err(refused) => error.set(Some(refused)),
                }
                asking.set(false);
            }));
        }
        move || live.set(false)
    });
    let everyone = people.get();
    let options = std::iter::once(choice(Str::default(), "Choose a person".into()))
        .chain(everyone.iter().flat_map(|check| &check.people).map(|person| choice(person.id.clone(), person.name.clone())));
    let answer = answer.get();
    let answer = answer.as_ref().and_then(|check| check.result.as_ref()).map(|found| {
        let lines = found.lines.iter().map(|line| {
            let (class, text) = if line.allowed { (styles::badgeGood, "Allowed") } else { (styles::fieldError, "Not allowed") };
            jsx! {
                <div key={line.label.clone()} className={styles::listRow}>
                    <div className={styles::listRowMain}>
                        <span className={styles::listRowTitle}>{line.label.clone()}</span>
                        <span className={styles::listRowMeta}>{line.why.clone()}</span>
                    </div>
                    <span className={class}>{said(text)}</span>
                </div>
            }
        });
        jsx! {
            <div className={styles::card} data-flx="relay.access-check.answer">
                <strong>{found.headline.clone()}</strong>
                <div className={styles::list}>{lines.collect::<Vec<_>>()}</div>
                {found.notes.iter().map(|note| jsx! { <Note key={note.clone()}>{note.clone()}</Note> }).collect::<Vec<_>>()}
                <div className={styles::row}>
                    <Button small variant={ButtonVariant::Secondary} onClick={move || again.update(|times| *times += 1)}>{said("Check again")}</Button>
                </div>
            </div>
        }
    });
    jsx! {
        <SettingsSection id="relay-access-check" title={said("Check access")}
            description={said("What one person can do in this channel, and why. The server answers with its current rules, so save your changes first.")}>
            <div className={styles::stack} data-flx="relay.access-check">
                <ChoiceRow id="access-member" label={said("Person")} value={person.get()} options={options.collect::<Vec<_>>()}
                    onChange={move |id: Str| person.set(id)} />
                {person.get().is_empty().then(|| jsx! { <Note>{said("Choose a person to see what they can do here and why.")}</Note> })}
                {asking.get().then(|| jsx! { <Note>{said("Asking the server…")}</Note> })}
                {answer}
                <FieldError error={error.get()} />
            </div>
        </SettingsSection>
    }
}
