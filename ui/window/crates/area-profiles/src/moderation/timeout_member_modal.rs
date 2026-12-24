// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/modals/TimeoutMemberModal.tsx and TimeoutMemberOptions.ts

use super::{show_failure, tag_of};
use base::{tr, Id};
use css::TimeoutMemberModal as styles;
use state::member::guild_member_commands;
use state::User;
use std::rc::Rc;
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::Textarea;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

const ONE_HOUR_SECONDS: u32 = 60 * 60;

fn timeout_duration_options() -> Vec<ComboboxOption> {
    let options = [
        (60, tr!("60 seconds")),
        (5 * 60, tr!("5 minutes")),
        (10 * 60, tr!("10 minutes")),
        (ONE_HOUR_SECONDS, tr!("1 hour")),
        (24 * ONE_HOUR_SECONDS, tr!("1 day")),
        (7 * 24 * ONE_HOUR_SECONDS, tr!("1 week")),
    ];
    let options = options.map(|(seconds, label)| ComboboxOption { value: Some(seconds.to_string().into()), label, is_disabled: false });
    options.to_vec()
}

#[component]
pub fn TimeoutMemberModal(guild_id: Id, target_user: Rc<User>) -> Node {
    let user_id = target_user.id;
    let selected_duration = use_state(|| ONE_HOUR_SECONDS);
    let reason = use_state(Str::default);
    let is_submitting = use_state(|| false);
    let tag = tag_of(&target_user);
    let settings_path: Str = format!("{} > {}", tr!("Community settings"), tr!("Activity log")).into();
    let choose = move |value: Option<Str>| {
        if let Some(seconds) = value.and_then(|value| value.parse().ok()) {
            selected_duration.set(seconds);
        }
    };
    let timeout = with!((tag) move || {
        is_submitting.set(true);
        let until = js_sys::Date::now() + f64::from(selected_duration.get()) * 1000.0;
        let written = reason.get();
        let reason = Some(Str::from(written.trim().to_owned())).filter(|reason| !reason.is_empty());
        view::spawn(with!((tag) async move {
            match guild_member_commands::timeout(guild_id, user_id, Some(until), reason).await {
                Ok(()) => {
                    toast_commands::brief_success(tr!("Timed out {targetUserTag}", targetUserTag = tag));
                    modal_commands::pop();
                }
                Err(_) => show_failure(tr!("Failed to time out member. Try again."), false),
            }
            is_submitting.set(false);
        }));
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="moderation.timeout-member-modal.modal-root">
            <modal::Header title={tr!("Time out {tag}", tag = &tag)} data-flx="moderation.timeout-member-modal.modal-header" />
            <modal::Content data-flx="moderation.timeout-member-modal.modal-content">
                <modal::ContentLayout data-flx="moderation.timeout-member-modal.modal-content-layout">
                    <modal::Description data-flx="moderation.timeout-member-modal.helper-text">
                        <Trans>"Prevent "</Trans>
                        <strong data-flx="moderation.timeout-member-modal.strong"><Trans>{&tag}</Trans></strong>
                        <Trans>" from sending messages, reacting, and joining voice channels for the specified duration."</Trans>
                    </modal::Description>
                    <Combobox
                        label={tr!("Timeout duration")}
                        description={tr!("How long they stay timed out.")}
                        value={Str::from(selected_duration.get().to_string())}
                        onChange={choose}
                        options={timeout_duration_options()}
                        disabled={is_submitting.get()}
                        data-flx="moderation.timeout-member-modal.form-select.set-selected-duration"
                    />
                    <Textarea
                        label={tr!("Reason (optional)")}
                        value={reason.get()}
                        onChange={move |event: InputEvent| reason.set(event.value().into())}
                        maxLength={512}
                        minRows={3.0}
                        disabled={is_submitting.get()}
                        data-flx="moderation.timeout-member-modal.textarea.set-reason"
                    />
                    <modal::Description className={styles::hint} data-flx="moderation.timeout-member-modal.hint">
                        <Trans>
                            {tr!("This reason will be displayed in the activity log in {activityLogSettingsPath}.", activityLogSettingsPath = settings_path)}
                        </Trans>
                    </modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="moderation.timeout-member-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} disabled={is_submitting.get()}
                    data-flx="moderation.timeout-member-modal.button.pop">
                    <Trans>{tr!("Cancel")}</Trans>
                </Button>
                <Button variant={ButtonVariant::Danger} onClick={timeout} disabled={is_submitting.get()}
                    data-flx="moderation.timeout-member-modal.button.timeout">
                    <Trans>{tr!("Timeout")}</Trans>
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
