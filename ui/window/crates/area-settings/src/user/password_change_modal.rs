// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/PasswordChangeModal.tsx

//! Relay signs in with names, so the source's steps with a code by email are never asked for and are left out.

use super::tabs::said;
use base::{texts, tr};
use state::user::user_commands;
use state::users;
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::{use_form, use_form_submit, Form, Input, Rules};
use ui::dialogs::{modal, ModalSize};
use ui::state::{ToastProps, ToastType};
use ui::stepped_carousel::SteppedCarousel;
use ui::{field, Button, ButtonVariant};
use view::prelude::*;

const STAGE: &str = "changePassword";

#[derive(Clone, Default, PartialEq)]
struct PasswordForm {
    current_password: String,
    new_password: String,
    confirm_password: String,
}

#[component]
pub fn PasswordChangeModal() -> Node {
    let form = use_form(PasswordForm::default);
    let setting_password = users().current_user().is_some_and(|user| !user.has_password());
    let submit = use_form_submit(
        form,
        &["current_password", "new_password", "confirm_password"],
        "new_password",
        move |data: PasswordForm| async move {
            if data.new_password != data.confirm_password {
                form.set_error("confirm_password", texts::PASSWORDS_DO_NOT_MATCH);
                return Ok(());
            }
            user_commands::update_password_with_sudo(&data.new_password, &data.current_password).await?;
            modal_commands::pop_by_type::<PasswordChangeModal>();
            let done = said(if setting_password { "Password set" } else { "Password changed" });
            toast_commands::create_toast(ToastProps::new(ToastType::Success, done));
            Ok(())
        },
    );
    let dots = "•".repeat(32);
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="user.password-change-modal.modal-root">
            <modal::Header title={if setting_password { tr!("Set a password") } else { tr!("Update your password") }}
                data-flx="user.password-change-modal.modal-header" />
            <modal::Content data-flx="user.password-change-modal.modal-content">
                <modal::ContentLayout data-flx="user.password-change-modal.modal-content-layout">
                    <SteppedCarousel step={STAGE} steps={["intro", "verifyEmail", STAGE].map(Str::Static).to_vec()}
                        data-flx="user.password-change-modal.stepped-carousel">
                        <Form onSubmit={submit.clone()} aria-label={tr!("Change password form")}
                            data-flx="user.password-change-modal.form.password-submit">
                            <modal::Description data-flx="user.password-change-modal.modal-description--3">
                                {said("Choose a new password. Your other devices are signed out.")}
                            </modal::Description>
                            <modal::InputGroup data-flx="user.password-change-modal.modal-input-group--2">
                                <Input data-flx="user.password-change-modal.input.current-password"
                                    {..form.register(field!(current_password), Rules::new())}
                                    autoComplete="current-password" autoFocus
                                    error={form.error("current_password")} label={tr!("Current password")}
                                    maxLength={256} required type="password" />
                                <Input data-flx="user.password-change-modal.input.password"
                                    {..form.register(field!(new_password), Rules::new())}
                                    autoComplete="new-password"
                                    error={form.error("new_password")} label={texts::NEW_PASSWORD}
                                    maxLength={256} minLength={10} placeholder={dots.clone()} required type="password" />
                                <Input data-flx="user.password-change-modal.input.password--2"
                                    {..form.register(field!(confirm_password), Rules::new())}
                                    autoComplete="new-password"
                                    error={form.error("confirm_password")} label={texts::CONFIRM_NEW_PASSWORD}
                                    maxLength={256} minLength={10} placeholder={dots} required type="password" />
                            </modal::InputGroup>
                        </Form>
                    </SteppedCarousel>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="user.password-change-modal.footer">
                <Button onClick={move || modal_commands::pop()} variant={ButtonVariant::Secondary} data-flx="user.password-change-modal.button.pop--3">
                    {said(texts::CANCEL)}
                </Button>
                <Button onClick={move || submit.run()} submitting={form.is_submitting()} data-flx="user.password-change-modal.button.submit">
                    {said(if setting_password { "Set password" } else { "Change password" })}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
