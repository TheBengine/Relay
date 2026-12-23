// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/report_flow/ReportFlowScreenView.tsx, ReportFlowOptionList.tsx,
// ReportFlowChecklist.tsx, ReportFlowBanner.tsx, ReportFlowSummary.tsx and ReportFlowThankYou.tsx

use super::walk::{answer_labels, screen_kind, ScreenKind, Walk};
use crate::relationship::relationship_action_utils::{show_block_user_confirmation, Confirmation};
use base::{tr, Id, Str};
use css::{
    ReportFlowChecklist as checklist_styles, ReportFlowOptionList as option_styles, ReportFlowScreenView as styles,
    ReportFlowSummary as summary_styles, ReportFlowThankYou as thanks_styles,
};
use icons::{ArrowSquareOutIcon, CaretRightIcon};
use shared::ExternalLink;
use state::app::report_flow_commands::{
    ReportFlowChecklist, ReportFlowOption, ReportFlowResponse, ReportFlowScreen, ReportFlowStep,
};
use state::user::nickname_utils::get_nickname;
use state::{relationships, runtime_config, User};
use std::collections::HashSet;
use std::rc::Rc;
use ui::checkbox::{Checkbox, CheckboxSize};
use ui::info_alert::InfoAlert;
use ui::timeline_list::{TimelineList, TimelineListItem};
use ui::{Button, ButtonVariant, Trans};
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;
use view::Fired;

#[component]
fn UrgentBanner() -> Node {
    jsx! {
        <InfoAlert data-flx="moderation.report-flow.report-flow-banner.banner">
            {tr!("If someone is in immediate danger, contact local emergency services first.")}
        </InfoAlert>
    }
}

#[component]
fn OptionList(options: Vec<ReportFlowOption>, on_choose: Callback<ReportFlowOption>) -> Node {
    let row = |option: &ReportFlowOption| {
        let is_link = &*option.outcome.kind == "link";
        let choice = option.clone();
        let choose = with!((choice, on_choose) move |_: MouseEvent| on_choose.call(choice.clone()));
        let end = if is_link {
            jsx! { <>
                <span className={option_styles::srOnly} data-flx="moderation.report-flow.report-flow-option-list.sr-only">{tr!("Opens in a new tab")}</span>
                <ArrowSquareOutIcon className={option_styles::icon} weight="bold" size={rem_from_px(18.0)} aria-hidden={true}
                    data-flx="moderation.report-flow.report-flow-option-list.icon" />
            </> }
        } else {
            jsx! {
                <CaretRightIcon className={cx![css::DirectionalIcons::mirrored, option_styles::icon]} weight="bold" size={rem_from_px(18.0)} aria-hidden={true}
                    data-flx="moderation.report-flow.report-flow-option-list.icon--2" />
            }
        };
        jsx! {
            <li key={&option.id} className={option_styles::item} data-flx="moderation.report-flow.report-flow-option-list.item">
                <FocusRing offset={-2}>
                    <button type="button" className={option_styles::row} onClick={choose}
                        data-flx="moderation.report-flow.report-flow-option-list.row.choose.button">
                        <span className={option_styles::label} data-flx="moderation.report-flow.report-flow-option-list.label">{&option.label}</span>
                        {end}
                    </button>
                </FocusRing>
            </li>
        }
    };
    jsx! {
        <ul className={option_styles::list} data-flx="moderation.report-flow.report-flow-option-list.list">
            {options.iter().map(row).collect::<Vec<_>>()}
        </ul>
    }
}

#[component]
fn Checklist(checklist: ReportFlowChecklist, checked: HashSet<Str>, on_toggle: Callback<Str>, aria_label: Str) -> Node {
    let rows = checklist.items.iter().map(|item| {
        let is_checked = checked.contains(&item.id);
        let id = item.id.clone();
        let toggle = with!((id, on_toggle) move |_: MouseEvent| on_toggle.call(id.clone()));
        jsx! {
            <li key={id} className={checklist_styles::item} data-flx="moderation.report-flow.report-flow-checklist.item">
                <FocusRing offset={-2}>
                    <button type="button" role="checkbox" aria-checked={is_checked} className={checklist_styles::row} onClick={toggle}
                        data-flx="moderation.report-flow.report-flow-checklist.row.toggle.button">
                        <Checkbox checked={is_checked} readOnly size={CheckboxSize(20.0)} aria-hidden={true} />
                        <span className={checklist_styles::text} data-flx="moderation.report-flow.report-flow-checklist.text">
                            <span className={checklist_styles::label} data-flx="moderation.report-flow.report-flow-checklist.label">{&item.label}</span>
                            {item.description.as_ref().map(|description| jsx! {
                                <span className={checklist_styles::description} data-flx="moderation.report-flow.report-flow-checklist.description">
                                    {description}
                                </span>
                            })}
                        </span>
                    </button>
                </FocusRing>
            </li>
        }
    });
    let rows: Vec<Node> = rows.collect();
    jsx! {
        <ul className={checklist_styles::list} aria-label={aria_label} data-flx="moderation.report-flow.report-flow-checklist.list">{rows}</ul>
    }
}

/// `preview`: what is reported, on the first screen only.
#[component]
pub fn ScreenView(
    screen: Rc<ReportFlowScreen>,
    checked: HashSet<Str>,
    on_choose_option: Callback<ReportFlowOption>,
    on_toggle_item: Callback<Str>,
    preview_heading: Option<Str>,
    preview: Option<Node>,
) -> Node {
    let kind = screen_kind(&screen);
    let shown = preview.map(|preview| jsx! {
        <section className={styles::section} data-flx="moderation.report-flow.report-flow-screen-view.section">
            {preview_heading.map(|heading| jsx! {
                <h4 className={styles::heading} data-flx="moderation.report-flow.report-flow-screen-view.heading">{heading}</h4>
            })}
            {preview}
        </section>
    });
    let answers = match &screen.checklist {
        Some(checklist) => jsx! {
            <Checklist checklist={checklist} checked={checked} onToggle={on_toggle_item} ariaLabel={&screen.title} />
        },
        None if kind != ScreenKind::Checklist && !screen.options.is_empty() => jsx! {
            <section className={styles::section} data-flx="moderation.report-flow.report-flow-screen-view.section--2">
                {screen.options_heading.as_ref().map(|heading| jsx! {
                    <h4 className={styles::heading} data-flx="moderation.report-flow.report-flow-screen-view.heading--2">{heading}</h4>
                })}
                <OptionList options={&screen.options} onChoose={on_choose_option} />
            </section>
        },
        None => Node::default(),
    };
    jsx! {
        <div className={styles::container} data-flx="moderation.report-flow.report-flow-screen-view.container">
            {shown}
            {screen.urgent.then(|| jsx! { <UrgentBanner /> })}
            {answers}
        </div>
    }
}

#[component]
fn AnswerList(flow: Rc<ReportFlowResponse>, steps: Vec<ReportFlowStep>) -> Node {
    let items = answer_labels(&flow, &steps).into_iter().enumerate().map(|(index, label)| {
        let key = format!("{index}:{label}").into();
        TimelineListItem { key, content: jsx! { <>{label}</> } }
    });
    let items: Vec<TimelineListItem> = items.collect();
    jsx! { <TimelineList ordered clampLines items={items} data-flx="moderation.report-flow.report-flow-summary.report-flow-answer-list.answers" /> }
}

#[component]
pub fn Summary(flow: Rc<ReportFlowResponse>, walk: Walk, preview_heading: Str, preview: Node) -> Node {
    let disclaimer = match &flow.guidelines_url {
        Some(url) => jsx! { <>
            <Trans>"Only report what you honestly believe breaks the rules. Misusing reports goes against our "</Trans>
            <ExternalLink href={url} data-flx="moderation.report-flow.report-flow-summary.external-link">
                <Trans>"community guidelines"</Trans>
            </ExternalLink>
            <Trans>"."</Trans>
        </> },
        None => jsx! { <>
            {tr!("Only report what you honestly believe breaks the rules, and please don't send the same report twice.")}
        </> },
    };
    jsx! {
        <div className={summary_styles::container} data-flx="moderation.report-flow.report-flow-summary.container">
            <p className={summary_styles::disclaimer} data-flx="moderation.report-flow.report-flow-summary.disclaimer">{disclaimer}</p>
            {walk.is_urgent(&flow).then(|| jsx! { <UrgentBanner /> })}
            <section className={summary_styles::section} data-flx="moderation.report-flow.report-flow-summary.section">
                <h4 className={summary_styles::heading} data-flx="moderation.report-flow.report-flow-summary.heading">{preview_heading}</h4>
                {preview}
            </section>
            <section className={summary_styles::section} data-flx="moderation.report-flow.report-flow-summary.section--2">
                <h4 className={summary_styles::heading} data-flx="moderation.report-flow.report-flow-summary.heading--2">{tr!("Your answers")}</h4>
                <AnswerList flow={&flow} steps={walk.steps.clone()} />
            </section>
        </div>
    }
}

#[component]
pub fn ThankYou(
    report_sent: bool,
    product_name: Str,
    block_target: Option<Rc<User>>,
    ended_on_start: bool,
    guild_id: Option<Id>,
    channel_id: Option<Id>,
) -> Node {
    let body = if report_sent && runtime_config().is_self_hosted() {
        tr!("This community's moderators get your report and see that it came from you. The person you reported is not told, unless they are a moderator.")
    } else if report_sent {
        tr!("The {productName} safety team will review your report. We won't reveal that it came from you.", productName = product_name)
    } else if ended_on_start {
        tr!("Thanks for telling us. This doesn't break our rules on its own, so we didn't send a report. If it targets someone or uses slurs, report it again and choose Abusive or harmful content.")
    } else {
        tr!("Thanks for telling us. This doesn't break our rules on its own, so we didn't send a report.")
    };
    let options = block_target.map(|target| {
        let is_blocked = relationships().is_blocked(target.id);
        let name = get_nickname(&target, guild_id, channel_id);
        let block = with!((target) move |_: Fired| show_block_user_confirmation(&target, Confirmation::default()));
        jsx! {
            <section className={thanks_styles::section} data-flx="moderation.report-flow.report-flow-thank-you.section">
                <h4 className={thanks_styles::heading} data-flx="moderation.report-flow.report-flow-thank-you.heading">{tr!("Your options")}</h4>
                <div className={thanks_styles::r#box} data-flx="moderation.report-flow.report-flow-thank-you.box">
                    <div className={thanks_styles::row} data-flx="moderation.report-flow.report-flow-thank-you.row">
                        <div className={thanks_styles::rowText} data-flx="moderation.report-flow.report-flow-thank-you.row-text">
                            <span className={thanks_styles::rowTitle} data-flx="moderation.report-flow.report-flow-thank-you.row-title">
                                {tr!("Block {name}", name = name)}
                            </span>
                            <span className={thanks_styles::rowDescription} data-flx="moderation.report-flow.report-flow-thank-you.row-description">
                                {tr!("Hides their messages and stops them messaging you")}
                            </span>
                        </div>
                        <Button variant={if is_blocked { ButtonVariant::Secondary } else { ButtonVariant::Danger }} small fitContent
                            disabled={is_blocked} onClick={block}
                            data-flx="moderation.report-flow.report-flow-thank-you.button.show-block-user-confirmation">
                            {if is_blocked { tr!("Blocked") } else { tr!("Block") }}
                        </Button>
                    </div>
                </div>
            </section>
        }
    });
    jsx! {
        <div className={thanks_styles::container} data-flx="moderation.report-flow.report-flow-thank-you.container">
            <p className={thanks_styles::body} data-flx="moderation.report-flow.report-flow-thank-you.body">{body}</p>
            {options}
        </div>
    }
}
