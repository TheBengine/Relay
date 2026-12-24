// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/RelayConnectionsTab.tsx

//! The Network page: the communities one has joined, and how Relay connects for new invitations.

use crate::relay::components::relay_controls::{said, FieldError, Note};
use crate::relay::modals::{Typed, TypedConfirmModal};
use crate::relay::screens::open_flow;
use crate::relay::state::flow_types::Params;
use css::RelaySettings as styles;
use host::relay::{self, RelayError};
use serde::Deserialize;
use serde_json::{json, Value};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::form::Switch;
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent};
use ui::radio_group::{RadioGroup, RadioOption};
use ui::warning_alert::WarningAlert;
use ui::{Button, ButtonVariant};
use ui_base::utils::futures::both;
use view::prelude::*;

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Mode {
    value: Str,
    label: Str,
    explanation: Str,
    available: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Connection {
    mode: Str,
    modes: Vec<Mode>,
    allow_plain_public_login: bool,
    saved_choice_unavailable: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Community {
    url: Str,
    name: Str,
    connected: bool,
    current: bool,
    account_free: bool,
    /// Joined with only a name: no password yet.
    #[serde(default)]
    guest: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Communities {
    communities: Vec<Community>,
}

#[derive(Clone, Copy, PartialEq)]
struct Network {
    connection: State<Option<Rc<Connection>>>,
    communities: State<Option<Rc<Communities>>>,
    error: State<Option<RelayError>>,
}

impl Network {
    async fn load(self) {
        let connection = relay::invoke::<Connection>("connection.get", &());
        let (connection, communities) = both(connection, relay::invoke::<Communities>("communities.list", &())).await;
        match connection.and_then(|connection| Ok((connection, communities?))) {
            Ok((connection, communities)) => rx::batch(|| {
                self.connection.set(Some(Rc::new(connection)));
                self.communities.set(Some(Rc::new(communities)));
            }),
            Err(refused) => self.error.set(Some(refused)),
        }
    }

    fn run(self, method: &'static str, params: Value) {
        self.error.set(None);
        view::spawn(async move {
            match relay::invoke::<Value>(method, &params).await {
                Ok(_) => self.load().await,
                Err(refused) => self.error.set(Some(refused)),
            }
        });
    }

    /// Both signing out and removing ask first. The dialog shows a refusal, such as for the last community.
    fn confirm_leave(self, community: &Community, remove: bool) {
        let name = if community.name.is_empty() { &community.url } else { &community.name };
        let title: Str = if remove { format!("Remove {name} from this PC?") } else { format!("Sign out of {name}?") }.into();
        // A guest has no password to come back with.
        let (body, label) = match (community.guest, remove) {
            (true, true) => ("You joined as a guest. Removing it signs you out, and your place and your messages on this PC are gone. To keep them, choose Keep your place first.", "Remove anyway"),
            (true, false) => ("You joined as a guest. If you sign out, your place and your messages on this PC are gone. To keep them, choose Keep your place first.", "Sign out anyway"),
            (false, true) => ("This signs you out here and removes the saved connection. Your server, account, messages and encryption keys are kept. You can add the community again later with an invitation.", "Remove from this PC"),
            (false, false) => ("Relay forgets the saved sign-in for this community on this PC. The community stays in your list, and you can sign in again with your password.", "Sign out"),
        };
        let url = community.url.clone();
        let run = Typed::new(move |_| {
            let params = json!({"url": url});
            async move {
                relay::invoke::<Value>(if remove { "communities.remove" } else { "communities.sign_out" }, &params).await?;
                self.load().await;
                Ok(())
            }
        });
        modal_commands::push(modal_commands::modal(move || jsx! {
            <TypedConfirmModal title={title.clone()} body={body} confirmLabel={label} run={run.clone()} />
        }));
    }

    fn community(self, community: &Community) -> Node {
        let Community { url, name, connected, current, account_free, guest } = community.clone();
        let flow = |kind: &'static str| with!((url) move || open_flow(kind, with_url(&url), None));
        let community = community.clone();
        let leave = |remove: bool| with!((community) move || self.confirm_leave(&community, remove));
        jsx! {
            <div key={url.clone()} className={styles::listRow} data-flx="relay.connections.community">
                <div className={styles::listRowMain}>
                    <span className={styles::listRowTitle}>{name}</span>
                    <span className={styles::listRowMeta}>{if account_free { "Account-free connection".into() } else { url.clone() }}</span>
                </div>
                <div className={styles::row}>
                    {guest.then(|| jsx! { <span className={styles::badgeWarn} data-flx="relay.connections.guest">{said("Guest")}</span> })}
                    {(guest && connected).then(|| jsx! {
                        <Button small onClick={flow("keep_place")} data-flx="relay.connections.keep-place">{said("Keep your place")}</Button>
                    })}
                    {if connected {
                        jsx! { <span className={styles::badgeGood}>{said("Connected")}</span> }
                    } else {
                        jsx! { <Button small variant={ButtonVariant::Secondary} onClick={flow("sign_in")}>{said("Sign in")}</Button> }
                    }}
                    {(connected && !current).then(|| jsx! {
                        <Button small variant={ButtonVariant::Secondary} onClick={with!((url) move || self.run("communities.switch", json!({"url": url})))}>
                            {said("Show its settings")}
                        </Button>
                    })}
                    {connected.then(|| jsx! { <Button small variant={ButtonVariant::Secondary} onClick={leave(false)}>{said("Sign out")}</Button> })}
                    <Button small variant={ButtonVariant::Danger} onClick={leave(true)}>{said("Remove")}</Button>
                </div>
            </div>
        }
    }
}

fn with_url(url: &Str) -> Params {
    Params::from_iter([("url".to_string(), json!(url))])
}

#[component]
pub fn RelayConnectionsTab() -> Node {
    let network = Network { connection: use_state(|| None), communities: use_state(|| None), error: use_state(|| None) };
    use_effect((), move || {
        view::spawn(network.load());
        let told = relay::on_topic("connection", move |_| view::spawn(network.load()));
        move || drop(told)
    });
    if !relay::is_connected() {
        return super::not_connected("Connection settings are not available");
    }
    let communities = network.communities.get();
    let connection = network.connection.get();
    let error = network.error.get();
    let none_joined = communities.as_ref().is_some_and(|of| of.communities.is_empty());
    let how_to_connect = connection.as_ref().map(|connection| {
        let modes = connection.modes.iter().map(|mode| {
            RadioOption::new(mode.value.clone(), mode.label.clone()).desc(mode.explanation.clone()).disabled(!mode.available)
        });
        jsx! {
            <SettingsSection id="relay-connections-method" isAdvanced defaultExpanded={connection.saved_choice_unavailable} title={said("How to connect")}
                description={said("Used when you join a community with an invitation. Communities you already joined keep the way they connect.")}>
                <div className={styles::stack}>
                    {connection.saved_choice_unavailable.then(|| jsx! {
                        <WarningAlert title={said("Your saved connection method is unavailable in this copy of Relay.")}>
                            {said("Your saved iroh-only choice needs a copy of Relay with iroh. Choose another option here if you want a different connection.")}
                        </WarningAlert>
                    })}
                    <RadioGroup options={modes.collect::<Vec<_>>()} value={connection.mode.clone()}
                        onChange={move |mode: Str| network.run("connection.patch", json!({"mode": mode}))} data-flx="relay.connections.mode" />
                    <FieldError error={error.clone()} field="mode" />
                </div>
            </SettingsSection>
        }
    });
    let advanced = connection.as_ref().map(|connection| jsx! {
        <SettingsSection id="relay-connections-advanced" title={said("Advanced")} isAdvanced defaultExpanded={connection.allow_plain_public_login}>
            <Switch label={said("Allow signing in without encryption over the internet")}
                description={said("Only for an address that starts with http:// and is not on your home network. Anyone on the way can read your password. Automatic never uses such an address unless this is on. If you need it only once, Relay asks when you join.")}
                value={connection.allow_plain_public_login}
                onChange={move |on: bool| network.run("connection.patch", json!({"allow_plain_public_login": on}))} />
        </SettingsSection>
    });
    jsx! {
        <SettingsTabContainer>
            <SettingsTabContent>
                <Note>{said("How Relay connects, and your saved self-hosted communities.")}</Note>
                <SettingsSection id="relay-connections-communities" title={said("Your communities")} description={said("Manage the servers you have joined.")}>
                    <div className={styles::list}>
                        {none_joined.then(|| jsx! { <Note>{said("Your joined communities will appear here.")}</Note> })}
                        {communities.iter().flat_map(|of| &of.communities).map(|one| network.community(one)).collect::<Vec<_>>()}
                        <div className={styles::row}>
                            <Button small onClick={|| open_flow("join", Params::new(), None)} data-flx="relay.connections.add">{said("Add a community")}</Button>
                            <Button small variant={ButtonVariant::Secondary} onClick={|| open_flow("host_setup", Params::new(), None)}
                                data-flx="relay.connections.host">
                                {said("Host a server on this PC")}
                            </Button>
                        </div>
                    </div>
                </SettingsSection>
                {how_to_connect}
                {advanced}
                <FieldError error={error} />
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
