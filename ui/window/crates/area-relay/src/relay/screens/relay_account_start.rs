// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/screens/RelayAccountStart.tsx

use super::{open_account, open_flow, Completed, OnDone};
use crate::auth::auth_layout_context::{use_auth_presentation, AuthCardVariant};
use crate::auth::sign_in_with_session;
use crate::relay::relay_startup::set_start_login_completer;
use crate::relay::state::account_entry::AccountIntent;
use crate::relay::state::flow_types::{PanelView, Params};
use crate::relay::state::relay_connection::{relay_connection, ProblemState};
use base::tr;
use css::{LoginPage as login_styles, RelayAccountStart as styles};
use host::relay;
use serde::Deserialize;
use serde_json::{json, Value};
use ui::{Button, ButtonVariant, Trans};
use view::{portal, prelude::*};

const OPEN_FAILED: &str = "Relay signed in, but this window could not open the community. Try signing in again below.";

#[derive(Clone, PartialEq, Deserialize)]
struct SavedCommunity {
    url: Str,
    #[serde(default)]
    name: Str,
    #[serde(default)]
    guest: bool,
}

impl SavedCommunity {
    fn shown(&self) -> Str {
        if self.name.is_empty() { self.url.clone() } else { self.name.clone() }
    }
}

#[derive(Deserialize)]
struct Communities {
    #[serde(default)]
    communities: Vec<SavedCommunity>,
    /// A login that is open in Relay's core, to sign the page in with.
    #[serde(default)]
    resume: Option<Str>,
}

#[derive(Clone, Copy, PartialEq)]
enum Account {
    Unknown,
    Unavailable,
    Available,
    Connected,
}

fn url_of(community: &SavedCommunity) -> Params {
    Params::from_iter([("url".to_string(), Value::from(community.url.as_str()))])
}

/// Relay's start and sign-in screen. The guest's home is local until an
/// invitation or an explicit account flow succeeds.
#[component]
pub fn RelayAccountStart() -> Node {
    use_auth_presentation(AuthCardVariant::Standard);
    let error = use_state(|| None::<Str>);
    let account = use_state(|| Account::Unknown);
    let guest = use_state(|| false);
    let communities = use_state(Vec::<SavedCommunity>::new);
    let resume = use_state(|| None::<Str>);

    let reload = move || {
        if !relay::is_connected() {
            return;
        }
        view::spawn(async move {
            let asked = relay::invoke::<PanelView>("panel.get", &json!({"panel": "account", "guild_id": null})).await;
            let section = asked.ok().and_then(|view| view.sections.into_iter().find(|section| section.id == "relay-account"));
            account.set(match section {
                Some(section) if section.actions.iter().any(|action| action.id == "sign_out") => Account::Connected,
                Some(section) if !section.fields.is_empty() || !section.actions.is_empty() => Account::Available,
                _ => Account::Unavailable,
            });
        });
        view::spawn(async move {
            if let Ok(answer) = relay::invoke::<Communities>("communities.list", &()).await {
                rx::batch(|| {
                    communities.set(answer.communities.into_iter().filter(|item| !item.guest).collect());
                    resume.set(answer.resume.filter(|login| !login.is_empty()));
                });
            }
        });
    };
    use_effect((), move || {
        reload();
        let told = relay::on_topic("connection", move |_| reload());
        move || drop(told)
    });

    // The login this page is signing in with, or has.
    let resumed = use_ref(|| None::<Str>);
    let finish = use_memo((), || {
        OnDone::new(move |done| {
            let login = done.get("login").and_then(Value::as_str).filter(|login| !login.is_empty());
            let Some(login) = login.map(|login| Str::from(login.to_string())) else {
                reload();
                return Completed::SigningIn(Box::pin(async { false }));
            };
            error.set(None);
            resumed.set(Some(login.clone()));
            Completed::SigningIn(Box::pin(async move {
                let signed_in = sign_in_with_session(&login).await;
                if signed_in {
                    router::transition_to("/channels/@me");
                } else {
                    error.set(Some(OPEN_FAILED.into()));
                }
                signed_in
            }))
        })
    });

    // Relay is still signed in to a server, only this page is not: carry on
    // without asking. Relay says nothing after the person logged out.
    // A dialog opened here can be signed in before its last step: a new server
    // still has to be shared. Entering then would start the dialog over, so
    // this waits until it has finished or was closed.
    let in_dialog = use_state(|| false);
    let opened = move || {
        in_dialog.set(true);
        rx::when(|| !crate::relay::modals::is_any_open(), move || in_dialog.set(false)).forever();
    };
    use_effect((in_dialog.get(), resume.get()), with!((finish) move || {
        let Some(login) = resume.get().filter(|login| !in_dialog.get() && resumed.get().as_ref() != Some(login)) else { return };
        let done = Params::from_iter([("login".to_string(), Value::from(login.as_str()))]);
        if let Completed::SigningIn(work) = finish.call(done) {
            view::spawn(async move { let _ = work.await; });
        }
    }));
    use_effect((), with!((finish) move || {
        set_start_login_completer(Some(finish));
        || set_start_login_completer(None)
    }));

    if !relay::is_connected() {
        return Node::Empty;
    }

    let open = |kind: &'static str| with!((finish) move || { open_flow(kind, Params::new(), Some(finish.clone())); opened() });
    let sign_in_to = |item: &SavedCommunity| {
        let params = url_of(item);
        with!((finish) move || { open_flow("sign_in", params.clone(), Some(finish.clone())); opened() })
    };
    let open_relay = |intent: AccountIntent| with!((finish) move || { open_account(intent, finish.clone()); opened() });
    let known = communities.get();
    let account = account.get();
    let account_ready = matches!(account, Account::Available | Account::Connected);
    let account_buttons = account_ready.then(|| jsx! { <>
        <Button type="button" variant={ButtonVariant::Primary} fitContainer onClick={open_relay(AccountIntent::SignIn)} data-flx="relay.account-start.continue">
            {if account == Account::Connected { jsx! { <Trans>"Open Relay"</Trans> } } else { jsx! { <Trans>"Sign in to Relay"</Trans> } }}
        </Button>
        {(account == Account::Available).then(|| jsx! {
            <button type="button" className={styles::link} onClick={open_relay(AccountIntent::Register)} data-flx="relay.start.register">
                <Trans>"Create a Relay account"</Trans>
            </button>
        })}
    </> });
    let alert = error.get().map(|error| jsx! { <p className={styles::error} role="alert" data-flx="relay.start.error">{error}</p> });

    if guest.get() {
        return portal(jsx! {
            <div className={styles::home} data-flx="relay.guest.home">
                <nav className={styles::rail} aria-label="Servers">
                    <span className={styles::mark} aria-hidden="true">"R"</span>
                    <button type="button" className={styles::plus} aria-label="Join with an invitation" title="Join with an invitation"
                        onClick={open("join")} data-flx="relay.guest.plus">
                        <span aria-hidden="true">"+"</span>
                    </button>
                </nav>
                <div className={styles::workspace}>
                    <header className={styles::bar}>
                        <strong><Trans>"Guest"</Trans></strong>
                        <button type="button" className={styles::link} onClick={move || { error.set(None); guest.set(false) }}>
                            <Trans>"Back to sign in"</Trans>
                        </button>
                    </header>
                    <div className={styles::empty}>
                        <h1><Trans>"Welcome to Relay"</Trans></h1>
                        <p><Trans>"Use the + button to join a server whenever you have an invitation."</Trans></p>
                        <Button type="button" variant={ButtonVariant::Primary} fitContainer onClick={open("join")} data-flx="relay.start.join">
                            <Trans>"Join with an invitation"</Trans>
                        </Button>
                        <Button type="button" variant={ButtonVariant::Secondary} fitContainer onClick={open("host_setup")} data-flx="relay.start.host">
                            <Trans>"Host a server on this PC"</Trans>
                        </Button>
                        <details className={styles::more}>
                            <summary><Trans>"Saved servers and other options"</Trans></summary>
                            <div className={styles::actions}>
                                {known.iter().map(|item| jsx! {
                                    <Button key={item.url.clone()} type="button" variant={ButtonVariant::Secondary} fitContainer onClick={sign_in_to(item)}>
                                        {item.shown()}
                                    </Button>
                                }).collect::<Vec<_>>()}
                                <Button type="button" variant={ButtonVariant::Secondary} fitContainer onClick={open("sign_in")} data-flx="relay.start.sign-in">
                                    <Trans>"Sign in to a server"</Trans>
                                </Button>
                            </div>
                        </details>
                        {alert}
                        {account_ready.then(|| jsx! { <div className={styles::account}>{account_buttons}</div> })}
                    </div>
                </div>
            </div>
        }, &dom::body());
    }

    // Servers this person already has a login on come first: after a sign-in
    // has ended there is nothing to join again.
    let ended = relay_connection().problems().into_iter().filter(|problem| problem.state == ProblemState::SignIn);
    let quieter = if account_ready { ButtonVariant::Secondary } else { ButtonVariant::Primary };
    jsx! {
        <div className={login_styles::form} data-flx="relay.start-screen">
            <h1 className={login_styles::title}><Trans>"Welcome to Relay"</Trans></h1>
            <div className={styles::actions}>
                {account_buttons}
                {ended.map(|problem| jsx! {
                    <p key={problem.url.clone()} className={styles::error} role="status" data-flx="relay.start.ended">
                        {if problem.guest {
                            jsx! { <Trans>{tr!("Your guest place in {name} has ended. Ask for a new invitation to come back.", name = &problem.name)}</Trans> }
                        } else {
                            jsx! { <Trans>{tr!("Your sign-in to {name} has ended.", name = &problem.name)}</Trans> }
                        }}
                    </p>
                }).collect::<Vec<_>>()}
                {known.iter().take(3).map(|item| jsx! {
                    <Button key={item.url.clone()} type="button" variant={quieter} fitContainer onClick={sign_in_to(item)} data-flx="relay.start.saved-server">
                        <Trans>{tr!("Sign in to {name}", name = item.shown())}</Trans>
                    </Button>
                }).collect::<Vec<_>>()}
                <Button type="button" variant={if known.is_empty() { quieter } else { ButtonVariant::Secondary }} fitContainer
                    onClick={move || { error.set(None); guest.set(true) }} data-flx="relay.start.guest">
                    <Trans>"Continue as guest"</Trans>
                </Button>
                <button type="button" className={styles::link} onClick={open("join")} data-flx="relay.start.invite">
                    <Trans>"I have an invitation"</Trans>
                </button>
            </div>
            {alert}
        </div>
    }
}
