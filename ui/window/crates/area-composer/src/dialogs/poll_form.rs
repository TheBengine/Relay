// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/poll/PollForm.tsx, with ui/fluxer-patches/messaging/0008

use super::use_poll_draft::PollDraft;
use base::{tr, Str};
use css::PollForm as styles;
use icons::{PlusIcon, TrashIcon};
use base::numbers::number;
use ui::components::form::{Input, Textarea};
use ui::components::switch_group::{SwitchGroup, SwitchGroupItem};
use ui::{Button, ButtonVariant};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

#[component]
fn PollAnswerField(text: Str, position: usize, max_length: f64, can_remove: bool, on_change: Callback<Str>, on_remove: Callback) -> Node {
    let label = tr!("Answer {number}", number = position);
    let length = text.encode_utf16().count() as f64;
    let counter = jsx! {
        <span className={styles::counter} aria-hidden="true" data-flx="messaging.poll-form.poll-answer-field.counter">
            {number(length)}"/"{number(max_length)}
        </span>
    };
    jsx! {
        <div className={styles::answerRow} data-flx="messaging.poll-form.poll-answer-field.answer-row">
            <div className={styles::answerInput} data-flx="messaging.poll-form.poll-answer-field.answer-input">
                <Input value={text} maxLength={max_length as u32} placeholder={label.clone()} aria-label={label}
                    onChange={move |event: AnyEvent| on_change.call(event.value().into())} right_element={counter}
                    data-flx="messaging.poll-form.poll-answer-field.input.change" />
            </div>
            {can_remove.then(|| jsx! {
                <FocusRing offset={-2.0}>
                    <button type="button" className={styles::removeButton} aria-label={tr!("Remove answer {number}", number = position)}
                        onClick={move || on_remove.call(())} data-flx="messaging.poll-form.poll-answer-field.remove-button.remove">
                        <TrashIcon weight="fill" data-flx="messaging.poll-form.poll-answer-field.trash-icon" />
                    </button>
                </FocusRing>
            })}
        </div>
    }
}

#[component]
pub fn PollForm(draft: PollDraft, question_ref: Ref<Option<HtmlElement>>) -> Node {
    let answers_label_id = use_id();
    let limits = draft.limits();
    let errors = draft.errors.get();
    let answers = draft.answers.get();
    let can_add = (answers.len() as f64) < limits.answers;
    let fields: Vec<Node> = answers.iter().enumerate().map(|(index, answer)| {
        let key = answer.key;
        jsx! {
            <PollAnswerField key={key} text={answer.text.clone()} position={index + 1} max_length={limits.answer_length}
                can_remove={draft.can_remove()} on_change={move |text: Str| draft.update_answer(key, text)}
                on_remove={move |(): ()| draft.remove_answer(key)} />
        }
    }).collect();
    jsx! {
        <div className={styles::form} data-flx="messaging.poll-form.form">
            <Textarea ref={question_ref} label={tr!("Question")} value={draft.question.get()} placeholder={tr!("What do you want to ask?")}
                max_length={limits.question_length as u32} min_rows={1.0} max_rows={4.0} show_character_count={true}
                error={errors.question.then(|| tr!("Enter a question."))}
                onChange={move |event: AnyEvent| draft.set_question(event.value().into())} data-flx="messaging.poll-form.textarea.change" />
            <div className={styles::answers} role="group" aria-labelledby={answers_label_id.clone()} data-flx="messaging.poll-form.answers">
                <span id={answers_label_id} className={styles::sectionLabel} data-flx="messaging.poll-form.section-label">{tr!("Answers")}</span>
                {fields}
                {errors.answers.then(|| jsx! {
                    <span className={styles::error} role="alert" data-flx="messaging.poll-form.error">{tr!("Add at least two different answers.")}</span>
                })}
                {can_add.then(|| jsx! {
                    <div className={styles::addAnswer} data-flx="messaging.poll-form.add-answer">
                        <Button variant={ButtonVariant::Secondary} small={true}
                            leftIcon={jsx! { <PlusIcon weight="bold" data-flx="messaging.poll-form.plus-icon" /> }}
                            onClick={move || draft.add_answer()} data-flx="messaging.poll-form.button.add-answer">
                            {tr!("Add answer")}
                        </Button>
                    </div>
                })}
            </div>
            <SwitchGroup>
                <SwitchGroupItem label={tr!("Allow multiple answers")} value={draft.allow_multiselect.get()}
                    on_change={move |on: bool| draft.allow_multiselect.set(on)} />
            </SwitchGroup>
        </div>
    }
}
