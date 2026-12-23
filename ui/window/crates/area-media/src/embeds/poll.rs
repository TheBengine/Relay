// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/Poll.tsx and messaging/utils/PollUtils.ts
//
// Relay's polls have no end, no emoji and are never anonymous; what the source draws for those is left out.

use base::tr;
use css::Poll as styles;
use icons::{CheckIcon, Weight};
use state::messaging::poll_commands::set_votes;
use state::user::locale_utils::get_formatting_locale;
use state::{message_poll_votes, slots, Message};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::utils::percentage_formatting::format_rounded_percentage;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

#[derive(Clone, Debug, PartialEq)]
struct Answer {
    id: u32,
    text: Str,
    count: u32,
    me: bool,
    percent: f64,
}

fn get_poll_answers(poll: &base::wire::Poll, counts: &[base::wire::PollAnswerCount]) -> Vec<Answer> {
    let of = |id: u32| counts.iter().find(|entry| entry.id == id);
    let ids = poll.answers.iter().map(|answer| (answer.answer_id.or(0), &answer.poll_media.text));
    let total: u32 = ids.clone().map(|(id, _)| of(id).map_or(0, |entry| entry.count)).sum();
    ids.map(|(id, text)| {
        let count = of(id).map_or(0, |entry| entry.count);
        Answer {
            id,
            text: text.clone(),
            count,
            me: of(id).is_some_and(|entry| entry.me_voted.or(false)),
            percent: if total > 0 { f64::from(count) / f64::from(total) * 100.0 } else { 0.0 },
        }
    })
    .collect()
}

fn vote_count(count: u32) -> Str {
    tr!("{count, plural, one {# vote} other {# votes}}", count = count)
}

fn arrow_step(key: &str) -> Option<bool> {
    match key {
        "ArrowDown" | "ArrowRight" => Some(true),
        "ArrowUp" | "ArrowLeft" => Some(false),
        _ => None,
    }
}

/// What one can choose from.
#[component]
fn Choices(answers: Vec<Answer>, selection: Vec<u32>, is_multiple: bool, can_vote: bool, question_id: Str, on_toggle: Callback<u32>) -> Node {
    let group = use_ref(|| None::<HtmlElement>);
    let focusable = answers.iter().position(|answer| selection.contains(&answer.id)).unwrap_or(0);
    let ids = answers.iter().map(|answer| answer.id).collect::<Rc<[u32]>>();
    let rows = answers.into_iter().enumerate().map(|(index, answer)| {
        let selected = selection.contains(&answer.id);
        let id = answer.id;
        let key_down = with!((ids, on_toggle) move |event: KeyboardEvent| {
            let Some(is_forward) = arrow_step(&event.key()).filter(|_| !is_multiple) else { return };
            event.prevent_default();
            let next = if is_forward { index + 1 } else { index + ids.len() - 1 } % ids.len();
            let row = group.get().and_then(|group| group.children().item(next as u32));
            if let Some(row) = row {
                let _ = row.unchecked_ref::<HtmlElement>().focus();
            }
            if let Some(id) = ids.get(next) {
                on_toggle.call(*id);
            }
        });
        let is_stop = can_vote && (is_multiple || index == focusable);
        jsx! {
            <FocusRing key={id.to_string()} offset={-2.0} data-flx="channel.poll.choice-focus-ring">
                <button type="button" role={if is_multiple { "checkbox" } else { "radio" }}
                    aria-checked={if selected { "true" } else { "false" }} aria-disabled={if can_vote { "false" } else { "true" }}
                    tabIndex={if is_stop { 0 } else { -1 }}
                    className={cx![styles::choiceRow, (selected, styles::choiceRowSelected)]}
                    onClick={with!((on_toggle) move || on_toggle.call(id))} onKeyDown={key_down}
                    data-flx={if is_multiple { "channel.poll.choice-checkbox.toggle-answer" } else { "channel.poll.choice-radio.toggle-answer" }}
                >
                    <span className={styles::answerText} data-flx="channel.poll.choice-text">{answer.text}</span>
                    <span aria-hidden="true" data-flx="channel.poll.choice-indicator"
                        className={cx![styles::choiceMark, (is_multiple, styles::choiceMarkSquare), (selected, styles::choiceMarkChecked)]}>
                        <CheckIcon weight={Weight::Bold} data-flx="channel.poll.choice-indicator-icon" />
                    </span>
                </button>
            </FocusRing>
        }
    });
    let rows = rows.collect::<Vec<_>>();
    jsx! {
        <div ref={group} className={styles::answers} role={if is_multiple { "group" } else { "radiogroup" }} aria-labelledby={question_id}
            data-flx={if is_multiple { "channel.poll.choices" } else { "channel.poll.choices--2" }}>
            {rows}
        </div>
    }
}

/// How it stands.
#[component]
fn Results(answers: Vec<Answer>, on_open_voters: Callback<u32>) -> Node {
    let locale = get_formatting_locale();
    let has_mark = answers.iter().any(|answer| answer.me);
    let rows = answers.into_iter().map(|answer| {
        let votes = vote_count(answer.count);
        let label = tr!("Show voters for {answer}", answer = &answer.text);
        let id = answer.id;
        jsx! {
            <div key={id.to_string()} className={cx![styles::resultRow, (answer.me, styles::resultRowMine)]} data-flx="channel.poll.result-row">
                <div className={styles::resultFill} style={style! { "inline-size" => format!("{}%", answer.percent) }} aria-hidden="true"
                    data-flx="channel.poll.result-fill" />
                <div className={styles::resultMain} data-flx="channel.poll.result-main">
                    <span className={styles::answerText} data-flx="channel.poll.result-text">{&answer.text}</span>
                    <div className={styles::resultStats} data-flx="channel.poll.result-stats">
                        {if answer.count > 0 {
                            jsx! {
                                <FocusRing offset={-2.0} data-flx="channel.poll.voters-focus-ring">
                                    <button type="button" className={styles::votesButton} aria-label={format!("{label}, {votes}")}
                                        onClick={with!((on_open_voters) move || on_open_voters.call(id))}
                                        data-flx="channel.poll.votes-button.open-voters">
                                        {votes}
                                    </button>
                                </FocusRing>
                            }
                        } else {
                            jsx! { <span className={styles::votesLabel} data-flx="channel.poll.votes-label">{votes}</span> }
                        }}
                        <span className={styles::percent} data-flx="channel.poll.percent">
                            {format_rounded_percentage(&locale, answer.percent)}
                        </span>
                    </div>
                </div>
                {(!answer.me && has_mark).then(|| jsx! {
                    <span className={styles::voteMarkSpacer} aria-hidden="true" data-flx="channel.poll.vote-mark-spacer" />
                })}
                {answer.me.then(|| jsx! {
                    <>
                        <span className={styles::voteMark} aria-hidden="true" data-flx="channel.poll.my-vote-mark">
                            <CheckIcon weight={Weight::Bold} data-flx="channel.poll.my-vote-icon" />
                        </span>
                        <span className={styles::srOnly} data-flx="channel.poll.my-vote-label">{tr!("Your vote")}</span>
                    </>
                })}
            </div>
        }
    });
    let rows = rows.collect::<Vec<_>>();
    jsx! { <div className={styles::answers} data-flx="channel.poll.results">{rows}</div> }
}

#[component]
pub fn Poll(message: Rc<Message>, poll: Rc<base::wire::Poll>) -> Node {
    let question_id = use_id();
    let counts = message_poll_votes().get_items(message.id);
    let answers = get_poll_answers(&poll, &counts);
    let my_votes = answers.iter().filter(|answer| answer.me).map(|answer| answer.id).collect::<Vec<_>>();
    let has_voted = !my_votes.is_empty();
    let total: u32 = answers.iter().map(|answer| answer.count).sum();
    let selection = use_state(|| my_votes.clone());
    let is_dirty = use_state(|| false);
    let is_viewing_results = use_state(|| false);
    let dirty = is_dirty.get();
    use_effect((dirty, my_votes.clone()), move || {
        if !dirty {
            selection.set(my_votes);
        }
    });
    let viewing_results = is_viewing_results.get();
    let can_vote = !(message.is_sending() || message.has_failed());
    let is_multiple = poll.allow_multiselect;
    let (channel_id, message_id) = (message.channel_id, message.id);
    let toggle = Callback::new(move |id: u32| {
        if !can_vote {
            return;
        }
        is_dirty.set(true);
        let mut chosen = untracked(|| selection.get());
        if !is_multiple {
            chosen = vec![id];
        } else if chosen.contains(&id) {
            chosen.retain(|other| *other != id);
        } else {
            chosen.push(id);
        }
        selection.set(chosen);
    });
    let vote = move |answers: Vec<u32>| {
        set_votes(channel_id, message_id, &answers, false);
        is_dirty.set(false);
        is_viewing_results.set(false);
    };
    let open_voters = Callback::new(with!((message) move |answer: u32| {
        if slots::OPEN_POLL_VOTERS.is_filled() {
            slots::OPEN_POLL_VOTERS.call((message.clone(), answer));
        }
    }));
    let chosen = selection.get();
    let first_voted = answers.iter().find(|answer| answer.count > 0).map(|answer| answer.id);
    let hint = if is_multiple { tr!("Select one or more answers") } else { tr!("Select one answer") };
    let body = if has_voted || viewing_results {
        jsx! { <Results answers={answers} onOpenVoters={&open_voters} /> }
    } else {
        jsx! { <Choices answers={answers} selection={chosen.clone()} isMultiple={is_multiple} canVote={can_vote} questionId={&question_id} onToggle={toggle} /> }
    };
    let actions = if has_voted {
        jsx! {
            <Button variant={ButtonVariant::Secondary} small onClick={move || { vote(Vec::new()); selection.set(Vec::new()); }}
                data-flx="channel.poll.remove-vote-button.remove-vote">
                {tr!("Remove vote")}
            </Button>
        }
    } else {
        let is_empty = chosen.is_empty();
        jsx! {
            <>
                <Button variant={ButtonVariant::Secondary} small onClick={move || is_viewing_results.set(!viewing_results)}
                    data-flx="channel.poll.results-button.toggle-results">
                    {if viewing_results { tr!("Go back") } else { tr!("Show results") }}
                </Button>
                {(!viewing_results).then(|| jsx! {
                    <Button variant={ButtonVariant::Primary} small disabled={is_empty} onClick={move || vote(chosen.clone())}
                        className={styles::voteButton} data-flx="channel.poll.vote-button.submit-vote">
                        {tr!("Vote")}
                    </Button>
                })}
            </>
        }
    };
    jsx! {
        <div className={styles::poll} role="group" aria-labelledby={&question_id} data-closed="false" data-flx="channel.poll.container">
            <div className={styles::header} data-flx="channel.poll.header">
                <div id={&question_id} className={styles::question} data-flx="channel.poll.question">{&poll.question.text}</div>
                <div className={styles::hint} data-flx="channel.poll.hint">{hint}</div>
            </div>
            {body}
            <div className={styles::footer} data-flx="channel.poll.footer">
                <div className={styles::footerMeta} data-flx="channel.poll.footer-meta">
                    {match first_voted {
                        Some(answer) => jsx! {
                            <FocusRing offset={-2.0} data-flx="channel.poll.total-focus-ring">
                                <button type="button" className={styles::votesButton} onClick={move || open_voters.call(answer)}
                                    data-flx="channel.poll.total-votes-button.open-voters">
                                    {vote_count(total)}
                                </button>
                            </FocusRing>
                        },
                        None => jsx! { <span data-flx="channel.poll.total-votes">{vote_count(total)}</span> },
                    }}
                </div>
                {can_vote.then(|| jsx! { <div className={styles::footerActions} data-flx="channel.poll.footer-actions">{actions}</div> })}
            </div>
        </div>
    }
}
