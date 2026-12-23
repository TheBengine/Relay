// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/ConfirmModal.tsx

use base::tr;
use css::ConfirmModal as styles;
use std::future::Future;
use std::pin::Pin;
use ui::commands::modal_commands;
use ui::dialogs::modal;
use ui::utils::modal_utils::ModalSize;
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// Work that a window waits for; `false` leaves the window open.
pub type Work = Pin<Box<dyn Future<Output = bool>>>;

/// `on_primary` hears whether the box is ticked. Work it answers with is waited for: `Some(Box::pin(async { .. }))`.
/// `checkbox` draws the box or switch from its value and what changes it. Showing a message is not here yet.
#[component]
pub fn ConfirmModal(
    title: Node,
    description: Node,
    primary_text: Option<Str>,
    #[default(ButtonVariant::Primary)] primary_variant: ButtonVariant,
    secondary_text: Option<Str>,
    hide_secondary: bool,
    #[default(ModalSize::Small)] size: ModalSize,
    on_primary: Option<Callback<bool, Option<Work>>>,
    on_secondary: Option<Callback<bool>>,
    checkbox: Option<Callback<(bool, Callback<bool>), Node>>,
    show_shift_bypass_confirmation_tip: bool,
    disable_auto_dismiss: bool,
) -> Node {
    let submitting = use_state(|| false);
    let checked = use_state(|| false);
    let initial_focus = use_ref(|| None::<HtmlElement>);
    fn close(key: Option<&Str>) {
        match key {
            Some(key) => modal_commands::pop_with_key(key),
            None => modal_commands::pop(),
        }
    }
    let has_primary = on_primary.is_some() && primary_text.is_some();
    let primary_click = with!((on_primary) move || {
        let Some(on_primary) = &on_primary else { return };
        let key = modal_commands::top_modal_key();
        let done = move |went_well: bool| {
            if went_well && !disable_auto_dismiss {
                close(key.as_ref());
            }
        };
        let Some(work) = on_primary.call(checked.get()) else { return done(true) };
        submitting.set(true);
        view::spawn(async move {
            done(work.await);
            submitting.set(false);
        });
    });
    let secondary_click = with!((on_secondary) move || {
        let key = modal_commands::top_modal_key();
        if let Some(on_secondary) = &on_secondary {
            on_secondary.call(checked.get());
        }
        close(key.as_ref());
    });
    let secondary = secondary_text.unwrap_or(tr!("Cancel"));
    let footer = if has_primary || on_secondary.is_some() {
        jsx! {
            <modal::Footer data-flx="app.confirm-modal.footer">
                {(!hide_secondary).then(|| jsx! {
                    <Button onClick={secondary_click} variant={ButtonVariant::Secondary} data-flx="app.confirm-modal.button.secondary-click">
                        {secondary}
                    </Button>
                })}
                {primary_text.filter(|_| has_primary).map(|text| jsx! {
                    <Button onClick={primary_click} submitting={submitting.get()} variant={primary_variant} ref={initial_focus}
                        data-flx="app.confirm-modal.button.primary-click">
                        {text}
                    </Button>
                })}
            </modal::Footer>
        }
    } else {
        // `Modal.DismissFooter` shows on phones only.
        Node::Empty
    };
    jsx! {
        <modal::Root size={size} initialFocusRef={initial_focus} centered={true} data-flx="app.confirm-modal.modal-root">
            <modal::Header title={title} data-flx="app.confirm-modal.modal-header" />
            <modal::Content data-flx="app.confirm-modal.modal-content">
                <modal::ContentLayout data-flx="app.confirm-modal.modal-content-layout">
                    <modal::Description data-flx="app.confirm-modal.modal-description">{description}</modal::Description>
                    {checkbox.map(|checkbox| checkbox.call((checked.get(), Callback::new(move |on| checked.set(on)))))}
                    {show_shift_bypass_confirmation_tip.then(|| jsx! {
                        <p className={styles::shiftBypassTip} data-flx="app.confirm-modal.shift-bypass-tip">
                            <span className={styles::shiftBypassTipLabel} data-flx="app.confirm-modal.shift-bypass-tip.label">{tr!("Pro tip:")}</span>
                            " "
                            {tr!("Hold Shift while choosing this action to skip this confirmation.")}
                        </p>
                    })}
                </modal::ContentLayout>
            </modal::Content>
            {footer}
        </modal::Root>
    }
}

/// Opens it for the crates that have no windows of their own (`slots::CONFIRM`).
pub fn open(asked: state::slots::Confirm) {
    modal_commands::push(move || {
        let run = asked.on_primary.clone();
        let variant = if asked.primary_variant == "danger" { ButtonVariant::Danger } else { ButtonVariant::Primary };
        jsx! {
            <ConfirmModal title={asked.title.clone()} description={asked.description.clone()} primaryText={asked.primary_text.clone()} primaryVariant={variant}
                onPrimary={Callback::new(move |_: bool| { run(); None::<Work> })} />
        }
    });
}
