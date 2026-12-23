// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/ConfirmModal.tsx

use super::{modal, ModalSize};
use crate::commands::modal_commands;
use crate::utils::use_element_overflow::{use_element_overflow, OverflowAxis};
use crate::utils::Work;
use crate::{Button, ButtonVariant};
use base::{texts, tr};
use css::ConfirmModal as styles;
use view::prelude::*;
use view::web::Element;

/// Draws the tick box or switch of a question from whether it is on, and what to call with the new answer:
/// `|(checked, on_change)| jsx! { <Checkbox checked={checked} onChange={on_change}>"Delete messages"</Checkbox> }`.
pub type ConfirmChoice = Callback<(bool, Callback<bool>), Node>;

/// Asks before something is done, or only says something when there is no `on_primary`.
#[component]
pub fn ConfirmModal(
    title: Node,
    description: Node,
    /// The message this is about, drawn by the caller.
    // TODO: the source draws it itself from a message record, with the stores of messages and channels
    // (Channels, area-messages' Message): previewContext LIST_POPOUT, removeTopSpacing and the behaviorOverrides there.
    message_preview: Node,
    primary_text: Node,
    #[default(ButtonVariant::Primary)] primary_variant: ButtonVariant,
    /// "Cancel" if there is none.
    secondary_text: Node,
    /// `secondaryText={false}` in the source.
    hide_secondary: bool,
    #[default(ModalSize::Small)] size: ModalSize,
    /// Is told whether the choice was ticked. The window closes when this is done.
    on_primary: Option<Callback<bool, Work>>,
    on_secondary: Option<Callback<bool>>,
    checkbox_content: Option<ConfirmChoice>,
    toggle_switch_content: Option<ConfirmChoice>,
    show_shift_bypass_confirmation_tip: bool,
    disable_auto_dismiss: bool,
) -> Node {
    let submitting = use_state(|| false);
    let checked = use_state(|| false);
    let preview = use_state(|| None::<Element>);
    let preview_ref = use_callback((), move |node: Option<Element>| preview.set(node));
    let initial_focus = use_ref(|| None::<HtmlElement>);
    let is_preview_overflowing = use_element_overflow(preview.get(), OverflowAxis::Vertical);
    let close = |own_key: Option<Str>| match own_key {
        Some(key) => modal_commands::pop_with_key(&key),
        None => modal_commands::pop(),
    };
    let has_primary = on_primary.is_some() && !primary_text.is_empty();
    let has_footer_action = has_primary || on_secondary.is_some();
    let primary_click = move || {
        let Some(on_primary) = &on_primary else { return };
        let own_key = modal_commands::top_modal_key();
        submitting.set(true);
        let work = on_primary.call(checked.get());
        view::spawn(async move {
            work.await;
            if !disable_auto_dismiss {
                close(own_key);
            }
            submitting.set(false);
        });
    };
    let secondary_click = move || {
        let own_key = modal_commands::top_modal_key();
        if let Some(on_secondary) = &on_secondary {
            on_secondary.call(checked.get());
        }
        close(own_key);
    };
    let choice = |content: Option<ConfirmChoice>| content.map(|draw| draw.call((checked.get(), Callback::new(move |on| checked.set(on)))));
    jsx! {
        <modal::Root size={size} initialFocusRef={initial_focus} centered data-flx="app.confirm-modal.modal-root">
            <modal::Header title={title} data-flx="app.confirm-modal.modal-header" />
            <modal::Content data-flx="app.confirm-modal.modal-content">
                <modal::ContentLayout data-flx="app.confirm-modal.modal-content-layout">
                    <modal::Description data-flx="app.confirm-modal.modal-description">{description}</modal::Description>
                    {choice(checkbox_content)}
                    {choice(toggle_switch_content)}
                    {(!message_preview.is_empty()).then(|| jsx! {
                        <div ref={preview_ref} className={cx![styles::messagePreview, (is_preview_overflowing, styles::messagePreviewOverflowing)]}
                            data-flx="app.confirm-modal.message-preview">
                            {message_preview}
                        </div>
                    })}
                    {show_shift_bypass_confirmation_tip.then(|| jsx! {
                        <p className={styles::shiftBypassTip} data-flx="app.confirm-modal.shift-bypass-tip">
                            <span className={styles::shiftBypassTipLabel} data-flx="app.confirm-modal.shift-bypass-tip.label">
                                {tr!("Pro tip:")}
                            </span>
                            " "
                            {tr!("Hold {keyboardShortcut} while choosing this action to skip this confirmation.", keyboardShortcut = "Shift")}
                        </p>
                    })}
                </modal::ContentLayout>
            </modal::Content>
            {has_footer_action.then(|| jsx! {
                <modal::Footer data-flx="app.confirm-modal.footer">
                    {(!hide_secondary).then(|| jsx! {
                        <Button onClick={secondary_click} variant={ButtonVariant::Secondary} data-flx="app.confirm-modal.button.secondary-click">
                            {if secondary_text.is_empty() { texts::CANCEL.into_node() } else { secondary_text }}
                        </Button>
                    })}
                    {has_primary.then(|| jsx! {
                        <Button onClick={primary_click} submitting={submitting.get()} variant={primary_variant} ref={initial_focus}
                            data-flx="app.confirm-modal.button.primary-click">
                            {primary_text}
                        </Button>
                    })}
                </modal::Footer>
            })}
        </modal::Root>
    }
}
