// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/poll/{CreatePollModal,PollForm}.tsx

use super::poll_draft::{use_poll_draft, PollDraft, PollDraftAnswer};
use base::numbers::number;
use base::text::utf16_len;
use base::tr;
use base::wire::PollRequest;
use css::PollForm as styles;
use icons::{PlusIcon, TrashIcon};
use ui::commands::modal_commands;
use ui::components::form::{Input, Textarea};
use ui::components::switch_group::{SwitchGroup, SwitchGroupItem};
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, FocusRing};
use view::prelude::*;

#[component]
fn PollAnswerField(answer: PollDraftAnswer, position: usize, can_remove: bool, draft: PollDraft) -> Node {
    let key = answer.key;
    let max_length = draft.limits.answer_length;
    let name = tr!("Answer {number}", number = position);
    let counter = jsx! {
        <span className={styles::counter} aria-hidden={true} data-flx="messaging.poll-form.poll-answer-field.counter">
            {number(utf16_len(&answer.text) as f64)}"/"{number(max_length)}
        </span>
    };
    jsx! {
        <div className={styles::answerRow} data-flx="messaging.poll-form.poll-answer-field.answer-row">
            <div className={styles::answerInput} data-flx="messaging.poll-form.poll-answer-field.answer-input">
                <Input value={answer.text} maxLength={max_length as u32} placeholder={name.clone()} aria-label={name}
                    onChange={move |event: AnyEvent| draft.set_answer(key, event.value().into())} rightElement={counter}
                    data-flx="messaging.poll-form.poll-answer-field.input.change" />
            </div>
            {can_remove.then(|| jsx! {
                <FocusRing offset={-2.0} data-flx="messaging.poll-form.poll-answer-field.remove-focus-ring">
                    <button type="button" className={styles::removeButton} aria-label={tr!("Remove answer {number}", number = position)}
                        onClick={move || draft.remove_answer(key)} data-flx="messaging.poll-form.poll-answer-field.remove-button.remove">
                        <TrashIcon weight="fill" data-flx="messaging.poll-form.poll-answer-field.trash-icon" />
                    </button>
                </FocusRing>
            })}
        </div>
    }
}

#[component]
fn PollForm(draft: PollDraft, question_ref: Ref<Option<HtmlElement>>) -> Node {
    let answers_label = use_id();
    let written = draft.state.get();
    let can_remove = written.can_remove();
    let answers = written.answers.into_iter().enumerate().map(|(index, answer)| jsx! {
        <PollAnswerField key={answer.key} answer={answer.clone()} position={index + 1} can_remove={can_remove} draft={draft} />
    });
    jsx! {
        <div className={styles::form} data-flx="messaging.poll-form.form">
            <Textarea ref={question_ref} label={tr!("Question")} value={written.question} placeholder={tr!("What do you want to ask?")}
                maxLength={draft.limits.question_length as u32} minRows={1.0} maxRows={4.0} showCharacterCount
                error={written.question_missing.then(|| tr!("Enter a question."))}
                onChange={move |event: AnyEvent| draft.set_question(event.value().into())} data-flx="messaging.poll-form.textarea.change" />
            <div className={styles::answers} role="group" aria-labelledby={answers_label.clone()} data-flx="messaging.poll-form.answers">
                <span id={answers_label} className={styles::sectionLabel} data-flx="messaging.poll-form.section-label">{tr!("Answers")}</span>
                {answers.collect::<Vec<_>>()}
                {written.answers_missing.then(|| jsx! {
                    <span className={styles::error} role="alert" data-flx="messaging.poll-form.error">
                        {tr!("Add at least two different answers.")}
                    </span>
                })}
                {draft.can_add().then(|| jsx! {
                    <div className={styles::addAnswer} data-flx="messaging.poll-form.add-answer">
                        <Button variant={ButtonVariant::Secondary} small
                            leftIcon={jsx! { <PlusIcon weight="bold" data-flx="messaging.poll-form.plus-icon" /> }}
                            onClick={move || draft.add_answer()} data-flx="messaging.poll-form.button.add-answer">
                            {tr!("Add answer")}
                        </Button>
                    </div>
                })}
            </div>
            <SwitchGroup data-flx="messaging.poll-form.switch-group">
                <SwitchGroupItem label={tr!("Allow multiple answers")} value={written.allow_multiselect}
                    onChange={move |on: bool| draft.set_allow_multiselect(on)}
                    data-flx="messaging.poll-form.switch-group-item.set-allow-multiselect" />
            </SwitchGroup>
        </div>
    }
}

/// `on_submit` says whether it was sent.
#[component]
fn CreatePollModal(on_submit: Callback<PollRequest, bool>) -> Node {
    let draft = use_poll_draft();
    let question_ref = use_ref(|| None::<HtmlElement>);
    let submit = move || {
        if draft.build_request().is_some_and(|request| on_submit.call(request)) {
            modal_commands::pop();
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} initialFocusRef={question_ref} data-flx="messaging.create-poll-modal.modal-root">
            <modal::Header title={tr!("Create a poll")} data-flx="messaging.create-poll-modal.modal-header" />
            <modal::Content data-flx="messaging.create-poll-modal.modal-content">
                <PollForm draft={draft} question_ref={question_ref} />
            </modal::Content>
            <modal::Footer data-flx="messaging.create-poll-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} data-flx="messaging.create-poll-modal.button.cancel">
                    {tr!("Cancel")}
                </Button>
                <Button variant={ButtonVariant::Primary} onClick={submit} data-flx="messaging.create-poll-modal.button.submit">
                    {tr!("Post")}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}

pub fn show_create_poll(on_submit: Callback<PollRequest, bool>) {
    modal_commands::push(move || jsx! { <CreatePollModal on_submit={on_submit.clone()} /> });
}
