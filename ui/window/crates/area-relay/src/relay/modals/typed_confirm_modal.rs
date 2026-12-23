// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/modals/TypedConfirmModal.tsx

use crate::relay::components::relay_controls::FieldError;
use css::RelaySettings as styles;
use host::relay::RelayError;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;
use view::IntoNode;

/// What confirming does, with the typed text. The dialog stays open and shows a refusal.
pub type Confirmed = Pin<Box<dyn Future<Output = Result<(), RelayError>>>>;

#[derive(Clone)]
pub struct Typed(Rc<dyn Fn(Str) -> Confirmed>);
impl Typed {
    pub fn new<F: Future<Output = Result<(), RelayError>> + 'static>(run: impl Fn(Str) -> F + 'static) -> Self {
        Self(Rc::new(move |typed| Box::pin(run(typed))))
    }
}
impl PartialEq for Typed {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A step that destroys something, confirmed by typing `expected`, or by the button alone.
/// The core checks the text again; this only keeps the button off until it is right.
#[component]
pub fn TypedConfirmModal(
    title: Str,
    body: Str,
    expected: Option<Str>,
    prompt: Option<Str>,
    confirm_label: Str,
    run: Typed,
) -> Node {
    let typed = use_state(Str::default);
    let busy = use_state(|| false);
    let error = use_state(|| None::<RelayError>);
    let confirm = move || {
        busy.set(true);
        error.set(None);
        let work = (run.0)(typed.get());
        view::spawn(async move {
            match work.await {
                Ok(()) => modal_commands::pop(),
                Err(refused) => error.set(Some(refused)),
            }
            busy.set(false);
        });
    };
    let is_wrong = expected.as_ref().is_some_and(|expected| *expected != typed.get());
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="relay.typed-confirm.root">
            <modal::Header title={title} />
            <modal::Content>
                <modal::ContentLayout>
                    <div className={styles::stack}>
                        <modal::Description>{body}</modal::Description>
                        {expected.is_some().then(|| jsx! {
                            <Input label={prompt.into_node()} value={typed.get()} maxLength={256} autoComplete="off" spellCheck={false}
                                onChange={move |event: AnyEvent| typed.set(event.value().into())} data-flx="relay.typed-confirm.input" />
                        })}
                        <FieldError error={error.get()} />
                    </div>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer>
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop}><Trans>"Cancel"</Trans></Button>
                <Button variant={ButtonVariant::Danger} disabled={is_wrong} submitting={busy.get()} onClick={confirm}>{confirm_label}</Button>
            </modal::Footer>
        </modal::Root>
    }
}
