// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/guild_admin/RelayReportsTab.tsx

//! The reports members sent about a message or a member of this community. Evidence is there only when the reporter
//! chose to share it, and the server's copy of a message only in a community without encryption.

use base::Id;
use host::http;
use serde::Deserialize;
use std::rc::Rc;
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent};
use ui::warning_alert::WarningAlert;
use ui::{Button, ButtonVariant};
use view::prelude::*;
use view::IntoNode;

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Person {
    username: Str,
    global_name: Option<Str>,
}
impl Person {
    fn name(&self) -> Str {
        self.global_name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| self.username.clone())
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Report {
    id: Str,
    reporter: Person,
    reported: Person,
    reason: Str,
    evidence: Str,
    message_copy: Str,
    about_message: bool,
    channel_name: Option<Str>,
    created_at: Str,
    resolved: bool,
}

fn when(iso: &Str) -> Str {
    let date = js_sys::Date::new(&iso.as_str().into());
    let language = web::window().and_then(|window| window.navigator().language());
    if date.get_time().is_nan() {
        return iso.clone();
    }
    String::from(date.to_locale_string(language.as_deref().unwrap_or("en-GB"), &web::wasm_bindgen::JsValue::UNDEFINED)).into()
}

fn muted() -> Style {
    style! { "color" => "var(--text-secondary)", "font-size" => "0.875rem", "line-height" => "1.4" }
}
fn quote(text: &Str) -> Node {
    let style = style! {
        "margin" => "0", "padding" => "8px 10px", "white-space" => "pre-wrap", "overflow-wrap" => "anywhere", "color" => "var(--text-primary)",
        "border-left" => "3px solid var(--background-modifier-accent, rgba(255,255,255,0.2))",
    };
    jsx! { <p style={style}>{text.clone()}</p> }
}
fn shared(title: &'static str, text: &Str) -> Option<Node> {
    (!text.is_empty()).then(|| jsx! { <div><span style={muted()}>{title}</span>{quote(text)}</div> })
}
fn list(children: Node) -> Node {
    jsx! { <div style={style! { "display" => "flex", "flex-direction" => "column", "gap" => "10px" }}>{children}</div> }
}

#[component]
fn ReportCard(report: Report, busy: bool, on_resolve: Callback) -> Node {
    let card = style! {
        "display" => "flex", "flex-direction" => "column", "gap" => "8px", "padding" => "12px 14px", "border-radius" => "8px",
        "background" => "var(--background-secondary, transparent)",
        "border" => "1px solid var(--background-modifier-accent, rgba(255,255,255,0.08))",
    };
    let place = match report.channel_name.as_ref().filter(|name| !name.is_empty()) {
        _ if !report.about_message => "About the member".to_string(),
        Some(channel) => format!("About a message in #{channel}"),
        None => "About a message".to_string(),
    };
    let resolved = if report.resolved { " · Resolved" } else { "" };
    jsx! {
        <div style={card} data-flx="relay.guild-admin.report">
            <div style={style! { "display" => "flex", "justify-content" => "space-between", "gap" => "12px", "align-items" => "baseline" }}>
                <strong style={style! { "color" => "var(--text-primary)" }}>{report.reported.name()}</strong>
                <span style={muted()}>{when(&report.created_at)}</span>
            </div>
            <span style={muted()}>{format!("{place} · reported by {}{resolved}", report.reporter.name())}</span>
            {quote(&report.reason)}
            {shared("Shared by the reporter", &report.evidence)}
            {shared("The server's copy of the message", &report.message_copy)}
            {(!report.resolved).then(|| jsx! {
                <div><Button small variant={ButtonVariant::Secondary} submitting={busy} onClick={on_resolve}>"Mark resolved"</Button></div>
            })}
        </div>
    }
}

#[derive(Clone, Copy)]
struct Reports {
    guild: Id,
    list: State<Option<Rc<Vec<Report>>>>,
    error: State<Option<&'static str>>,
    busy: State<Option<Str>>,
}
impl Reports {
    async fn load(self) {
        self.error.set(None);
        match http::get(format!("/guilds/{}/relay-reports", self.guild)).send::<Rc<Vec<Report>>>().await {
            Ok(list) => self.list.set(Some(list)),
            Err(_) => self.error.set(Some("Reports could not be loaded. Try again.")),
        }
    }
    async fn resolve(self, report: Str) {
        self.busy.set(Some(report.clone()));
        match http::post(format!("/guilds/{}/relay-reports/{report}/resolve", self.guild)).send::<()>().await {
            Ok(()) => self.load().await,
            Err(_) => self.error.set(Some("The report could not be marked resolved. Try again.")),
        }
        self.busy.set(None);
    }
    fn card(self, report: &Report) -> Node {
        let id = report.id.clone();
        let busy = self.busy.get().as_ref() == Some(&id);
        let key = id.clone();
        jsx! { <ReportCard key={key} report={report.clone()} busy={busy} onResolve={move || view::spawn(self.resolve(id.clone()))} /> }
    }
}

#[component]
pub fn RelayReportsTab(guild: Id) -> Node {
    let reports = Reports { guild, list: use_state(|| None), error: use_state(|| None), busy: use_state(|| None) };
    use_effect(guild, move || view::spawn(reports.load()));
    let all = reports.list.get();
    let error = reports.error.get();
    let (done, open): (Vec<&Report>, Vec<&Report>) = all.iter().flat_map(|all| all.iter()).partition(|report| report.resolved);
    let nothing = match &all {
        None if error.is_none() => Some("Loading reports…"),
        Some(_) if open.is_empty() => Some("No open reports."),
        _ => None,
    };
    let refresh = jsx! { <Button small variant={ButtonVariant::Secondary} onClick={move || view::spawn(reports.load())}>"Refresh"</Button> };
    jsx! {
        <SettingsTabContainer>
            <SettingsTabContent>
                {error.map(|error| jsx! { <WarningAlert title="Reports">{error}</WarningAlert> })}
                <SettingsSection id="relay-reports-open" title="Reports" actions={refresh}
                    description="Reports members sent about a message or a member. Only what the reporter chose to share is here; in an end-to-end encrypted community the server cannot read messages.">
                    {list(jsx! {
                        <>
                            {nothing.map(|text| jsx! { <span style={muted()}>{text}</span> })}
                            {open.iter().map(|report| reports.card(report)).collect::<Vec<_>>()}
                        </>
                    })}
                </SettingsSection>
                {(!done.is_empty()).then(|| jsx! {
                    <SettingsSection id="relay-reports-resolved" title="Resolved" isAdvanced defaultExpanded={false}>
                        {list(done.iter().map(|report| reports.card(report)).collect::<Vec<_>>().into_node())}
                    </SettingsSection>
                })}
            </SettingsTabContent>
        </SettingsTabContainer>
    }
}
