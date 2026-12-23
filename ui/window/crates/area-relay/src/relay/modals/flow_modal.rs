// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/modals/FlowModal.tsx

use crate::relay::components::relay_blocks::{Block, Field};
use crate::relay::components::relay_controls::{FieldError, Note};
use crate::relay::screens::{open_place, Completed, OnDone, Place};
use crate::relay::state::account_entry::{AccountEntry, AccountIntent};
use crate::relay::state::flow_submit::{first_text_field, submit_when_ready};
use crate::relay::state::flow_types::{FlowEvent, FlowKind, FlowView, Params};
use css::RelaySettings as styles;
use host::relay::{self, RelayError};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::dialogs::modal;
use ui::Button;
use view::prelude::*;

#[derive(Deserialize)]
struct Opened {
    flow_id: Str,
    view: FlowView,
}

/// What a dialog knows while it is open.
#[derive(Clone, Copy)]
struct Shown {
    view: State<Option<FlowView>>,
    error: State<Option<RelayError>>,
    pending: State<Option<Str>>,
}

struct Flow {
    id: RefCell<Option<Str>>,
    live: Cell<bool>,
    entry: AccountEntry,
    shown: Shown,
    on_done: Option<OnDone>,
}

fn close(id: Str) {
    view::spawn(async move { drop(relay::invoke::<Value>("flow.close", &json!({"flow_id": id})).await) });
}

impl Flow {
    fn present(self: &Rc<Self>, view: FlowView) {
        let action = self.id.borrow().is_some().then(|| self.entry.take(&view)).flatten();
        self.shown.view.set(Some(view));
        let Some(action) = action else { return };
        self.shown.pending.set(Some(action.into()));
        let (this, id) = (self.clone(), self.id.borrow().clone());
        view::spawn(async move {
            let answer = relay::invoke::<Value>("flow.action", &json!({"flow_id": id, "action": action})).await;
            if answer.is_err() {
                this.entry.cancel();
            }
            if this.live.get() {
                if let Err(refused) = answer {
                    this.shown.error.set(Some(refused));
                }
                this.shown.pending.update(|pending| *pending = pending.take().filter(|pending| *pending != *action));
            }
        });
    }

    fn told(self: &Rc<Self>, event: FlowEvent) {
        if !self.live.get() || Some(&event.flow_id) != self.id.borrow().as_ref() {
            return;
        }
        match event.view {
            Some(view) => self.present(view),
            None => {
                // Told twice, it must not sign in or go somewhere twice.
                self.live.set(false);
                modal_commands::pop();
                event.done.into_iter().for_each(|done| self.finish(done));
            }
        }
    }

    fn finish(&self, done: Params) {
        let place = Place::of(done.get("open"));
        let completed = self.on_done.as_ref().map(|on_done| on_done.call(done));
        match (completed, place) {
            // The start page signs in first and opens Home.
            (Some(Completed::SigningIn(signing_in)), place) => view::spawn(async move {
                if signing_in.await {
                    place.into_iter().for_each(open_place);
                }
            }),
            (_, Some(place)) => open_place(place),
            _ => {}
        }
    }
}

/// Draws one dialog that Relay's core drives, see `state/flow_types.rs`.
#[component]
pub fn FlowModal(kind: FlowKind, params: Rc<Params>, on_done: Option<OnDone>, account_intent: Option<AccountIntent>) -> Node {
    let shown = Shown { view: use_state(|| None), error: use_state(|| None), pending: use_state(|| None) };
    let flow_id = use_state(|| None::<Str>);
    let sending = use_ref(|| 0u32);

    use_effect((kind.clone(), params.clone(), on_done.clone(), account_intent), with!((kind) move || {
        let flow = Rc::new(Flow {
            id: RefCell::new(None),
            live: Cell::new(true),
            entry: AccountEntry::new(account_intent.filter(|_| kind == "relay_account")),
            shown,
            on_done,
        });
        let told = relay::on_topic("flow", with!((flow) move |value| {
            if let Ok(event) = FlowEvent::deserialize(value) {
                flow.told(event);
            }
        }));
        view::spawn(with!((flow) async move {
            match relay::invoke::<Opened>("flow.open", &json!({"kind": kind, "params": *params})).await {
                Ok(opened) if !flow.live.get() => close(opened.flow_id),
                Ok(opened) => {
                    flow.id.replace(Some(opened.flow_id.clone()));
                    flow_id.set(Some(opened.flow_id));
                    flow.present(opened.view);
                }
                Err(refused) if flow.live.get() => shown.error.set(Some(refused)),
                Err(_) => {}
            }
        }));
        move || {
            flow.live.set(false);
            drop(told);
            flow.id.take().into_iter().for_each(close);
        }
    }));

    let input = move |(field, value): (Str, Value)| {
        let Some(id) = flow_id.get() else { return };
        sending.update(|sending| *sending += 1);
        view::spawn(async move {
            if let Err(refused) = relay::invoke::<Value>("flow.input", &json!({"flow_id": id, "field": field, "value": value})).await {
                shown.error.set(Some(refused));
            }
            sending.update(|sending| *sending -= 1);
        });
    };
    let act = move |action: Str| {
        let Some(id) = flow_id.get() else { return };
        shown.pending.set(Some(action.clone()));
        shown.error.set(None);
        view::spawn(async move {
            if let Err(refused) = relay::invoke::<Value>("flow.action", &json!({"flow_id": id, "action": action})).await {
                shown.error.set(Some(refused));
            }
            shown.pending.set(None);
        });
    };
    // Enter does what the dialog's main button does.
    let submit = move || {
        if shown.pending.get().is_some() {
            return;
        }
        view::spawn(async move {
            while sending.get() > 0 {
                host::timers::sleep(5.0).await;
            }
            submit_when_ready(|| shown.view.get(), act).await;
        });
    };
    let view = shown.view.get();
    let pending = shown.pending.get();
    let focused = first_text_field(view.as_ref());
    let title = view.as_ref().map(|view| view.title.clone()).unwrap_or_default();
    let step = view.as_ref().and_then(|view| view.step.clone()).filter(|step| !step.is_empty());
    let (blocks, fields, actions) = view.map(|view| (view.blocks, view.fields, view.actions)).unwrap_or_default();
    jsx! {
        <modal::Root centered data-flx={format!("relay.flow.{kind}")}>
            <modal::Header title={title} />
            <modal::Content>
                <modal::ContentLayout>
                    <div className={styles::stack}>
                        {step.map(|step| jsx! { <Note>{step}</Note> })}
                        {blocks.into_iter().enumerate().map(|(at, block)| {
                            let key = format!("{at}-{}", block.kind());
                            jsx! { <Block key={key} block={block} /> }
                        }).collect::<Vec<_>>()}
                        {fields.into_iter().map(|field| {
                            let id = field.id().clone();
                            let first = focused.as_ref() == Some(&id);
                            jsx! { <Field key={id} autoFocus={first} field={field} onInput={input} onEnter={submit} /> }
                        }).collect::<Vec<_>>()}
                        <FieldError error={shown.error.get()} />
                    </div>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer>
                {actions.into_iter().map(|action| {
                    let id = action.id.clone();
                    let key = id.clone();
                    let submitting = pending.as_ref() == Some(&id) || action.busy;
                    jsx! {
                        <Button
                            key={key}
                            variant={ui::ButtonVariant::from(action.variant)}
                            disabled={!action.enabled || pending.is_some()}
                            submitting={submitting}
                            onClick={move || act(id.clone())}
                            data-flx={format!("relay.flow.{kind}.{}", action.id)}
                        >
                            {action.label}
                        </Button>
                    }
                }).collect::<Vec<_>>()}
            </modal::Footer>
        </modal::Root>
    }
}
