// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/components/RelayConnectionBar.tsx

use crate::relay::screens::open_flow;
use crate::relay::state::flow_types::Params;
use crate::relay::state::relay_connection::{relay_connection, ConnectionProblem, ProblemState};
use base::{tr, Id};
use state::slots::RelayGuildNotice;
use ui::nagbar::{Nagbar, NagbarButton, NagbarContent, NagbarTone};
use ui::Button;
use view::prelude::*;

/// Title and text for a community that shows no channels because Relay is not connected to it.
pub fn relay_guild_notice(guild: Id) -> Option<RelayGuildNotice> {
    let problem = relay_connection().of_guild(&guild.to_string())?;
    let name = &problem.name;
    Some(match problem.state {
        ProblemState::Connecting => RelayGuildNotice {
            title: tr!("Connecting to {name}", name),
            body: tr!("Its channels show here in a moment."),
            action: None,
        },
        ProblemState::Away | ProblemState::Refused => RelayGuildNotice {
            title: tr!("{name} can't be reached", name),
            body: tr!("Relay keeps trying. Its channels show here when it is back."),
            action: None,
        },
        ProblemState::SignIn | ProblemState::SignedOut => RelayGuildNotice {
            title: tr!("You're not signed in to {name}", name),
            body: if problem.guest { tr!("Ask for a new invitation to come back.") } else { tr!("Sign in to see its channels.") },
            action: (!problem.guest).then(|| jsx! {
                <Button fitContent onClick={with!((problem) move || sign_in(&problem))} data-flx="relay.guild-notice.sign-in">{tr!("Sign in")}</Button>
            }),
        },
    })
}

fn sentence(text: &str) -> String {
    if text.ends_with(['.', '!', '?']) { text.to_string() } else { format!("{text}.") }
}

fn sign_in(problem: &ConnectionProblem) {
    if problem.friends {
        open_flow("relay_account", Params::new(), None);
    } else {
        open_flow("sign_in", Params::from_iter([("url".to_string(), problem.url.as_str().into())]), None);
    }
}

fn away_text(away: &[ConnectionProblem]) -> Str {
    if let [only] = away {
        let name = &only.name;
        let reason = only.reason.as_ref().filter(|reason| only.state == ProblemState::Refused && !reason.is_empty());
        return match reason {
            Some(reason) => tr!("{name} doesn't let Relay in: {reason} Relay keeps trying.", name, reason = sentence(reason)),
            None => tr!("Can't reach {name}. Relay keeps trying, and messages you write are sent when it is back.", name),
        };
    }
    let names = away.iter().map(|problem| problem.name.as_str()).collect::<Vec<_>>().join(", ");
    tr!("Can't reach {names}. Relay keeps trying, and messages you write are sent when they are back.", names)
}

/// The lines above the window when Relay cannot reach a community, or when its sign-in has ended.
#[component]
pub fn RelayConnectionBar() -> Node {
    let connection = relay_connection();
    let away = connection.away();
    let away_line = (!away.is_empty()).then(|| {
        let text = away_text(&away);
        jsx! {
            <Nagbar tone={NagbarTone::NEUTRAL} onDismiss={move || connection.close(&away)}>
                <NagbarContent message={jsx! { <span role="status">{text}</span> }} />
            </Nagbar>
        }
    });
    let signed_out = connection.signed_out().into_iter().map(|problem| {
        let (name, key) = (&problem.name, problem.url.clone());
        let text = if problem.guest {
            tr!("Your guest place in {name} has ended. Ask for a new invitation to come back.", name)
        } else {
            tr!("Your sign-in to {name} has ended.", name)
        };
        let actions = if problem.guest {
            Node::Empty
        } else {
            jsx! { <NagbarButton onClick={with!((problem) move || sign_in(&problem))}>{tr!("Sign in again")}</NagbarButton> }
        };
        jsx! {
            <Nagbar key={key} tone={NagbarTone::ALERT} onDismiss={move || connection.close(std::slice::from_ref(&problem))}>
                <NagbarContent message={jsx! { <span role="status">{text}</span> }} actions={actions} />
            </Nagbar>
        }
    });
    jsx! { <>{away_line}{signed_out.collect::<Vec<_>>()}</> }
}
