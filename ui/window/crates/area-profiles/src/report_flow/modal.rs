// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/report_flow/ReportFlowModal.tsx

use super::failures;
use super::flows::{self, LoadState};
use super::screens::{ScreenView, Summary, ThankYou};
use super::target::{Context, TargetPreview};
use super::walk::{screen_kind, screen_of, Phase, ScreenKind, Walk};
use base::{tr, Str};
use css::{ReportFlowModal as styles, ReportFlowThankYou as thanks_styles};
use host::http::Error;
use state::app::report_flow_commands::{submit_report_flow, ReportFlowOption, ReportFlowResponse, ReportFlowScreen};
use state::relationships;
use state::user::locale_utils::get_current_locale;
use std::rc::Rc;
use ui::commands::{modal_commands, toast_commands};
use ui::components::spinner::Spinner;
use ui::dialogs::{modal, ModalSize};
use ui::state::toast::{ToastProps, ToastType};
use ui::stepped_carousel::SteppedCarousel;
use ui::{Button, ButtonVariant};
use view::prelude::*;
use view::Fired;

#[derive(Clone)]
struct Session {
    flow: Rc<ReportFlowResponse>,
    product_name: Str,
    walk: Walk,
}

impl PartialEq for Session {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.flow, &other.flow) && self.product_name == other.product_name && self.walk == other.walk
    }
}

/// Header and buttons stay those of the step still to be seen while the next one slides in.
#[derive(Clone, Default)]
struct Shown {
    load_failed: bool,
    session: Option<Session>,
}

impl Shown {
    fn screen(&self) -> Option<&ReportFlowScreen> {
        let session = self.session.as_ref()?;
        screen_of(&session.flow, &session.walk.screen_id)
    }
}

/// `onFinish`, once, and after the report on its way has arrived.
#[derive(Default)]
struct Finish {
    is_done: bool,
    is_sending: bool,
    is_closed: bool,
}

fn locale_direction(locale: &str) -> &'static str {
    let language = locale.split(['-', '_']).next().unwrap_or_default().to_lowercase();
    if matches!(&*language, "ar" | "he" | "fa" | "ur") { "rtl" } else { "ltr" }
}

/// What a refused report leaves on the summary.
#[derive(Clone, Default, PartialEq)]
struct Refused {
    note: Option<Str>,
    is_closed: bool,
}

#[component]
pub fn ReportFlowModal(context: Context, on_finish: Option<Callback>) -> Node {
    let locale: Str = get_current_locale();
    let target = context.kind();
    let load_state = flows::state_of(target, &locale);
    let session_state = use_state(|| None::<Session>);
    let submitting = use_state(|| false);
    let refused = use_state(Refused::default);
    let account_setup_error = use_state(|| None::<Error>);
    let block_target = use_memo((), with!((context) move || {
        untracked(|| context.reported_user().filter(|user| !relationships().is_blocked(user.id)))
    }));

    let mut session = session_state.get();
    if let Some(LoadState::Loaded { flow, product_name }) = &load_state {
        if !session.as_ref().is_some_and(|session| Rc::ptr_eq(&session.flow, flow)) {
            let same = session.take().filter(|session| session.flow.revision_hash == flow.revision_hash);
            if same.is_none() {
                refused.set(Refused::default());
            }
            let walk = same.map_or_else(|| Walk::start(flow), |session| session.walk);
            session = Some(Session { flow: flow.clone(), product_name: product_name.clone(), walk });
            session_state.set(session.clone());
        }
    }
    let load_failed = load_state == Some(LoadState::Error);
    let session = session.filter(|_| matches!(load_state, Some(LoadState::Loaded { .. })));
    let step_key: Str = match &session {
        Some(session) => session.walk.step_key(),
        None if load_failed => "load:error".into(),
        None => "load:loading".into(),
    };
    let now = Shown { load_failed, session: session.clone() };
    let shown_step_key = use_state(with!((step_key) move || step_key));
    let shown_frame = use_ref(with!((now) move || now));
    let shown = if shown_step_key.get() == step_key { now } else { shown_frame.get() };
    shown_frame.set(shown.clone());

    use_effect((target, locale.clone()), with!((locale) move || flows::revalidate(target, locale)));

    let finish = use_ref(Finish::default);
    let finish_flow = use_callback((), move |(): ()| {
        let was_done = finish.update(|finish| std::mem::replace(&mut finish.is_done, true));
        if let Some(on_finish) = on_finish.as_ref().filter(|_| !was_done) {
            on_finish.call(());
        }
    });
    use_effect((), with!((finish_flow) move || {
        Some(Cleanup::new(move || {
            let is_sending = finish.update(|finish| {
                finish.is_closed = true;
                finish.is_sending
            });
            if !is_sending {
                finish_flow.call(());
            }
        }))
    }));

    // What was pressed belongs to the step that is seen.
    let update_walk = move |update: &dyn Fn(&ReportFlowResponse, Walk) -> Walk| {
        refused.set(Refused { note: None, ..refused.get() });
        let (Some(current), Some(base)) = (session_state.get(), shown_frame.get().session) else { return };
        if current.walk.phase != Phase::Thanks && Rc::ptr_eq(&base.flow, &current.flow) {
            let walk = update(&current.flow, base.walk);
            session_state.set(Some(Session { walk, ..current }));
        }
    };
    let choose_option = Callback::new(with!((context) move |option: ReportFlowOption| {
        if &*option.outcome.kind == "link" {
            if let Some(url) = &option.outcome.url {
                shared::open_external_url(&context.link(url));
            }
            return;
        }
        update_walk(&|flow, walk| walk.choose(flow, &option.id));
    }));
    let toggle_item = Callback::new(move |item: Str| update_walk(&|flow, walk| walk.toggle(flow, &item)));
    let go_back = move |_: Fired| {
        refused.set(Refused::default());
        update_walk(&|_, walk| walk.back());
    };
    let go_on = move |_: Fired| update_walk(&|flow, walk| walk.next(flow));
    let retry_load = with!((locale) move |_: Fired| flows::load(target, locale.clone()));
    let submit = with!((context, locale, finish_flow) move |_: Fired| {
        let Some(session) = session_state.get().filter(|session| session.walk.phase == Phase::Summary) else { return };
        submitting.set(true);
        refused.set(Refused { note: None, ..refused.get() });
        account_setup_error.set(None);
        finish.update(|finish| finish.is_sending = true);
        let (context, locale, finish_flow) = (context.clone(), locale.clone(), finish_flow.clone());
        view::spawn(async move {
            let sent = submit_report_flow(&context.submission_target(), &session.flow, &session.walk.steps).await;
            let is_closed = finish.update(|finish| {
                finish.is_sending = false;
                finish.is_closed
            });
            if sent.is_ok() || is_closed {
                finish_flow.call(());
            }
            match sent {
                Ok(()) => update_walk(&|_, walk| walk.sent()),
                Err(error) if failures::is_outdated(&error) => {
                    toast_commands::create_toast(ToastProps::new(ToastType::Info, tr!("The report form changed. Please start again.")));
                    session_state.set(None);
                    flows::restart(target, locale);
                }
                Err(error) if failures::needs_account_setup(&error) => account_setup_error.set(Some(error)),
                Err(error) => {
                    let note = Some(failures::describe(&context, &error));
                    refused.set(Refused { note, is_closed: failures::is_terminal(&error) });
                }
            }
            submitting.set(false);
        });
    });

    let (fallback_title, preview_heading) = match target {
        "message" => (tr!("Report message"), tr!("Message you're reporting")),
        "user" => (tr!("Report profile"), tr!("Person you're reporting")),
        _ => (tr!("Report community"), tr!("Community you're reporting")),
    };
    let (title, subtitle) = match shown.session.as_ref() {
        None => (fallback_title, None),
        Some(Session { flow, walk, .. }) => match walk.phase {
            Phase::Screen => match shown.screen() {
                Some(screen) => (screen.title.clone(), screen.subtitle.clone()),
                None => (fallback_title, None),
            },
            Phase::Summary => (tr!("Check your report"), Some(tr!("Make sure this looks right before you send it."))),
            Phase::Notice => {
                let notice = flow.notices.iter().find(|notice| Some(&notice.id) == walk.notice_id.as_ref());
                (notice.map_or(fallback_title, |notice| notice.title.clone()), None)
            }
            Phase::Thanks if walk.report_sent => (tr!("Report sent"), None),
            Phase::Thanks => (tr!("Thanks for flagging this"), None),
        },
    };

    let preview = jsx! { <TargetPreview context={&context} /> };
    let account_notice = account_setup_error.get().map(|error| {
        let text = failures::describe_account_setup(&error);
        jsx! {
            <div className={styles::accountNotice} data-flx="moderation.report-flow.report-flow-modal.render-body.account-notice">
                <span className={styles::accountNoticeTitle} data-flx="moderation.report-flow.report-flow-modal.render-body.account-notice-title">
                    {tr!("Finish account setup first")}
                </span>
                <span className={styles::accountNoticeText} data-flx="moderation.report-flow.report-flow-modal.render-body.account-notice-text">{text}</span>
                <div className={styles::accountNoticeActions} data-flx="moderation.report-flow.report-flow-modal.render-body.account-notice-actions">
                    <Button variant={ButtonVariant::Secondary} small fitContent onClick={move |_: Fired| failures::open_account_setup(&error)}
                        data-flx="moderation.report-flow.report-flow-modal.render-body.button.open-report-account-setup">
                        {tr!("Finish account setup")}
                    </Button>
                </div>
            </div>
        }
    });
    let body = match &session {
        None if load_failed => jsx! {
            <p className={styles::loadError} data-flx="moderation.report-flow.report-flow-modal.render-body.load-error">
                {tr!("Couldn't load the report form.")}
            </p>
        },
        None => jsx! {
            <div className={styles::loading} data-flx="moderation.report-flow.report-flow-modal.render-body.loading"><Spinner /></div>
        },
        Some(Session { flow, walk, product_name }) => match walk.phase {
            Phase::Screen => match screen_of(flow, &walk.screen_id) {
                None => Node::default(),
                Some(screen) => {
                    let is_start = walk.steps.is_empty() && screen.id == flow.start_screen_id;
                    jsx! {
                        <ScreenView screen={Rc::new(screen.clone())} checked={walk.checked(&screen.id)} onChooseOption={choose_option}
                            onToggleItem={toggle_item} previewHeading={(is_start && target != "message").then_some(preview_heading)}
                            preview={is_start.then_some(preview)} />
                    }
                }
            },
            Phase::Summary => jsx! {
                <div className={styles::body} data-flx="moderation.report-flow.report-flow-modal.render-body.body">
                    <Summary flow={flow} walk={walk} previewHeading={preview_heading} preview={preview} />
                    {account_notice}
                    {refused.get().note.map(|note| jsx! {
                        <p className={styles::submitNote} role="alert" data-flx="moderation.report-flow.report-flow-modal.render-body.submit-note">{note}</p>
                    })}
                </div>
            },
            Phase::Notice => {
                let notice = flow.notices.iter().find(|notice| Some(&notice.id) == walk.notice_id.as_ref());
                notice.map_or_else(Node::default, |notice| jsx! {
                    <p className={thanks_styles::body} data-flx="moderation.report-flow.report-flow-notice.body">{&notice.body}</p>
                })
            }
            Phase::Thanks => jsx! {
                <ThankYou reportSent={walk.report_sent} productName={product_name} blockTarget={block_target}
                    endedOnStart={walk.screen_id == flow.start_screen_id} guildId={context.guild_id()} channelId={context.channel_id()} />
            },
        },
    };

    let back_button = shown.session.as_ref().is_some_and(|session| session.walk.can_go_back()).then(|| jsx! {
        <Button variant={ButtonVariant::Secondary} onClick={go_back} disabled={submitting.get()}
            data-flx="moderation.report-flow.report-flow-modal.render-footer.button.back">
            {tr!("Back")}
        </Button>
    });
    let footer = match &shown.session {
        None if shown.load_failed => jsx! {
            <modal::Footer stretchButtons data-flx="moderation.report-flow.report-flow-modal.render-footer.modal-footer">
                <Button onClick={retry_load} data-flx="moderation.report-flow.report-flow-modal.render-footer.button.retry-load">{tr!("Try again")}</Button>
            </modal::Footer>
        },
        None => Node::default(),
        Some(Session { flow, walk, .. }) => match (walk.phase, shown.screen().map(screen_kind)) {
            (Phase::Screen, Some(ScreenKind::Choice)) => match back_button {
                Some(back) => jsx! {
                    <modal::Footer stretchButtons data-flx="moderation.report-flow.report-flow-modal.render-footer.modal-footer--2">{back}</modal::Footer>
                },
                None => Node::default(),
            },
            (Phase::Screen, Some(kind)) => {
                let next = jsx! {
                    <Button onClick={go_on} disabled={kind == ScreenKind::Checklist && !walk.can_continue_checklist(flow)}
                        data-flx="moderation.report-flow.report-flow-modal.render-footer.button.next">
                        {tr!("Next")}
                    </Button>
                };
                match back_button {
                    None => jsx! {
                        <modal::Footer stretchButtons data-flx="moderation.report-flow.report-flow-modal.render-footer.modal-footer--3">{next}</modal::Footer>
                    },
                    Some(back) => jsx! {
                        <modal::Footer className={styles::splitFooter} data-flx="moderation.report-flow.report-flow-modal.render-footer.split-footer">
                            {back}
                            {next}
                        </modal::Footer>
                    },
                }
            }
            (Phase::Summary, _) => {
                let was_sent = session.as_ref().is_some_and(|session| session.walk.phase == Phase::Thanks);
                let action = if refused.get().is_closed {
                    jsx! {
                        <Button onClick={|_: Fired| modal_commands::pop()} data-flx="moderation.report-flow.report-flow-modal.render-footer.button.close-modal">
                            {tr!("Done")}
                        </Button>
                    }
                } else {
                    jsx! {
                        <Button variant={ButtonVariant::Danger} onClick={submit} submitting={submitting.get() || was_sent}
                            data-flx="moderation.report-flow.report-flow-modal.render-footer.button.submit">
                            {tr!("Send report")}
                        </Button>
                    }
                };
                jsx! {
                    <modal::Footer className={styles::splitFooter} data-flx="moderation.report-flow.report-flow-modal.render-footer.split-footer--2">
                        {back_button}
                        {action}
                    </modal::Footer>
                }
            }
            // `Modal.DismissFooter` is for phones only.
            _ => Node::default(),
        },
    };

    let dir = locale_direction(&locale);
    let direction = session.as_ref().map_or(1, |session| session.walk.direction) * if dir == "rtl" { -1 } else { 1 };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="moderation.report-flow.report-flow-modal.modal-root">
            <div className={styles::directionScope} dir={dir} data-flx="moderation.report-flow.report-flow-modal.direction-scope">
                <modal::Header title={title} data-flx="moderation.report-flow.report-flow-modal.modal-header">
                    {subtitle.map(|subtitle| jsx! {
                        <p className={styles::subtitle} data-flx="moderation.report-flow.report-flow-modal.subtitle">{subtitle}</p>
                    })}
                </modal::Header>
                <modal::Content className={styles::content} dir={dir} data-flx="moderation.report-flow.report-flow-modal.content">
                    <SteppedCarousel step={&step_key} steps={vec![step_key.clone()]} direction={direction} focusOnStepChange
                        data-flx="moderation.report-flow.report-flow-modal.stepped-carousel"
                        onStepShown={Callback::new(move |key: Str| shown_step_key.set(key))}>
                        {body}
                    </SteppedCarousel>
                </modal::Content>
                {footer}
            </div>
        </modal::Root>
    }
}
