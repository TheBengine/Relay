// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/BaseChangeNicknameModal.tsx

use crate::form_work::form_work;
use base::tr;
use css::BaseChangeNicknameModal as styles;
use host::http::Error;
use icons::XIcon;
use std::future::Future;
use std::pin::Pin;
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::{use_form, Form, Input, Rules, SetValue};
use ui::field;
use ui::dialogs::{modal, ModalSize};
use ui::hooks::use_cursor_at_end;
use ui::theme::rem_from_px;
use ui::{Button, FocusRing, Trans};
use view::prelude::*;

#[derive(Clone, PartialEq)]
struct FormInputs {
    nick: String,
}

pub type Saving = Pin<Box<dyn Future<Output = Result<(), Error>>>>;

/// `on_save` is told the new name, `None` when there is none any more.
#[component]
pub fn BaseChangeNicknameModal(current_nick: Str, display_name: Str, on_save: Callback<Option<Str>, Saving>) -> Node {
    let form = use_form(|| FormInputs { nick: current_nick.to_string() });
    let nick_ref = use_cursor_at_end();
    let submit = form.submit(move |data: FormInputs| {
        let saving = on_save.call(Some(data.nick.trim()).filter(|nick| !nick.is_empty()).map(|nick| nick.to_owned().into()));
        form_work(form, "nick", &["nick"], async move {
            saving.await?;
            toast_commands::brief_success(tr!("Nickname updated"));
            modal_commands::pop();
            Ok(())
        })
    });
    let rules = Rules::new().max_length(32, tr!("Nickname must not exceed 32 characters"));
    let clear = if form.watch(field!(nick)).is_empty() {
        Node::Empty
    } else {
        jsx! {
            <FocusRing offset={-2.0} data-flx="user.base-change-nickname-modal.focus-ring">
                <button type="button" className={styles::clearButton} onClick={move || form.set_value(field!(nick), String::new(), SetValue::default())}
                    aria-label={tr!("Clear nickname")} data-flx="user.base-change-nickname-modal.clear-button.set-value">
                    <XIcon size={rem_from_px(16.0)} weight="bold" data-flx="user.base-change-nickname-modal.x-icon" />
                </button>
            </FocusRing>
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="user.base-change-nickname-modal.modal-root">
            <Form onSubmit={submit} aria-label={tr!("Change nickname form")} data-flx="user.base-change-nickname-modal.form.submit">
                <modal::Header title={tr!("Change nickname")} data-flx="user.base-change-nickname-modal.modal-header" />
                <modal::Content data-flx="user.base-change-nickname-modal.modal-content">
                    <modal::ContentLayout data-flx="user.base-change-nickname-modal.modal-content-layout">
                        <Input
                            data-flx="user.base-change-nickname-modal.input.text"
                            {..form.register(field!(nick), rules)}
                            ref={nick_ref}
                            autoFocus={true}
                            type="text"
                            label={tr!("Nickname")}
                            placeholder={display_name}
                            maxLength={32}
                            error={form.error("nick")}
                            rightElement={clear}
                        />
                    </modal::ContentLayout>
                </modal::Content>
                <modal::Footer data-flx="user.base-change-nickname-modal.modal-footer">
                    <Button type="submit" submitting={form.is_submitting()} data-flx="user.base-change-nickname-modal.button.submit">
                        <Trans>{tr!("Save")}</Trans>
                    </Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}
