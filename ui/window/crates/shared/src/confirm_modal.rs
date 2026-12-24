// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/ConfirmModal.tsx

use std::future::Future;
use std::pin::Pin;
use ui::commands::modal_commands;
use ui::dialogs::{self, ConfirmChoice};
use ui::utils::modal_utils::ModalSize;
use ui::utils::work;
use ui::ButtonVariant;
use view::prelude::*;

/// Work that a window waits for; `false` leaves the window open.
pub type Work = Pin<Box<dyn Future<Output = bool>>>;

/// `ui::dialogs::ConfirmModal` for work that may fail: where the source throws, the work answers `false` and the window stays.
/// `on_primary` hears whether the box is ticked, and may answer `None` when there is nothing to wait for.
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
    checkbox: Option<ConfirmChoice>,
    show_shift_bypass_confirmation_tip: bool,
    disable_auto_dismiss: bool,
) -> Node {
    let primary = on_primary.map(|on_primary| {
        Callback::new(move |is_ticked: bool| {
            let own_key = modal_commands::top_modal_key();
            let waited_for = on_primary.call(is_ticked);
            work(async move {
                let went_well = match waited_for {
                    Some(waited_for) => waited_for.await,
                    None => true,
                };
                if !went_well || disable_auto_dismiss {
                    return;
                }
                match own_key {
                    Some(key) => modal_commands::pop_with_key(&key),
                    None => modal_commands::pop(),
                }
            })
        })
    });
    jsx! {
        <dialogs::ConfirmModal
            title={title}
            description={description}
            primaryText={primary_text.map_or(Node::Empty, IntoNode::into_node)}
            primaryVariant={primary_variant}
            secondaryText={secondary_text.map_or(Node::Empty, IntoNode::into_node)}
            hideSecondary={hide_secondary}
            size={size}
            onPrimary={primary}
            onSecondary={on_secondary}
            checkboxContent={checkbox}
            showShiftBypassConfirmationTip={show_shift_bypass_confirmation_tip}
            disableAutoDismiss
        />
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
