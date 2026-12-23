// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/StatusPage.ts

use base::wire::When;
use base::Str;
use serde::Deserialize;
use serde_json::Value;

const STATUS_PAGE_POLL_INTERVAL_MS: f64 = 60_000.0;
const STATUS_PAGE_POLL_JITTER_MS: f64 = 15_000.0;
const POLL_AFTER_MAINTENANCE_START_MS: f64 = 5_000.0;
const POLL_MIN_DELAY_MS: f64 = 10_000.0;
const STATUS_PAGE_RETRY_DELAYS_MS: [f64; 4] = [60_000.0, 300_000.0, 900_000.0, 1_800_000.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentStatus {
    Investigating,
    Identified,
    Monitoring,
    Resolved,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentImpact {
    Critical,
    Major,
    Minor,
    Maintenance,
}
/// In the order in which they matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MaintenanceStatus {
    InProgress,
    Scheduled,
    Completed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatusPageIncident {
    pub id: Str,
    pub name: Str,
    pub status: IncidentStatus,
    pub impact: IncidentImpact,
    pub url: Str,
    /// As the page writes it.
    pub updated_at: Str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatusPageMaintenance {
    pub id: Str,
    pub name: Str,
    pub status: MaintenanceStatus,
    pub start: Str,
    pub duration_minutes: u32,
    pub url: Str,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InstatusIncident {
    id: Str,
    name: Str,
    status: Str,
    impact: Str,
    url: Str,
    updated: Option<Str>,
    updated_at: Option<Str>,
    resolved: Option<Str>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct InstatusMaintenance {
    id: Str,
    name: Str,
    status: Str,
    url: Str,
    start: Str,
    duration: Value,
}

pub struct Summary {
    pub active_incident: Option<InstatusIncident>,
    pub active_maintenances: Vec<InstatusMaintenance>,
    pub is_under_maintenance: bool,
}

fn list<T: serde::de::DeserializeOwned>(of: Option<&Value>) -> Vec<T> {
    let all = of.and_then(Value::as_array).map_or(&[][..], |all| all);
    all.iter().filter_map(|one| T::deserialize(one).ok()).collect()
}

/// `None` when it is not a page of this kind.
pub fn read_summary(json: &str) -> Option<Summary> {
    let data: Value = serde_json::from_str(json).ok()?;
    let (page, incidents, maintenances) = (data.get("page"), data.get("activeIncidents"), data.get("activeMaintenances"));
    let known = page.is_some_and(Value::is_object) || [incidents, maintenances].iter().flatten().any(|list| list.is_array());
    known.then(|| Summary {
        active_incident: list(incidents).into_iter().find(|one: &InstatusIncident| one.status != "RESOLVED" && one.resolved.is_none()),
        active_maintenances: list(maintenances),
        is_under_maintenance: page.and_then(|page| page.get("status")).and_then(Value::as_str) == Some("UNDERMAINTENANCE"),
    })
}

pub fn read_component_maintenances(json: &str) -> Vec<InstatusMaintenance> {
    let Ok(data) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    let components = data.as_array().or_else(|| data.get("components")?.as_array());
    components.into_iter().flatten().flat_map(|component| list(component.get("activeMaintenances"))).collect()
}

/// As `Number.parseInt`: the digits at the beginning count.
fn parse_maintenance_duration_minutes(duration: &Value) -> Option<u32> {
    let text = match duration {
        Value::String(text) => text.trim().to_string(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    let digits: String = text.strip_prefix('+').unwrap_or(&text).chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|minutes| *minutes > 0)
}

fn normalize_maintenance(maintenance: &InstatusMaintenance) -> Option<StatusPageMaintenance> {
    let status = match maintenance.status.as_str() {
        "NOTSTARTEDYET" => MaintenanceStatus::Scheduled,
        "INPROGRESS" => MaintenanceStatus::InProgress,
        "COMPLETED" => MaintenanceStatus::Completed,
        _ => return None,
    };
    let duration_minutes = parse_maintenance_duration_minutes(&maintenance.duration)?;
    (!maintenance.start.is_empty()).then(|| StatusPageMaintenance {
        id: maintenance.id.clone(),
        name: maintenance.name.clone(),
        status,
        start: maintenance.start.clone(),
        duration_minutes,
        url: maintenance.url.clone(),
    })
}

/// What goes on now, else what comes; the first of several.
pub fn select_active_status_page_maintenance(maintenances: &[InstatusMaintenance]) -> Option<StatusPageMaintenance> {
    let active = maintenances.iter().filter_map(normalize_maintenance).filter(|one| one.status != MaintenanceStatus::Completed);
    active.min_by_key(|one| one.status)
}

pub fn incident_of(incident: Option<InstatusIncident>, maintenance: Option<&StatusPageMaintenance>) -> Option<StatusPageIncident> {
    if let Some(incident) = incident {
        return Some(StatusPageIncident {
            status: match incident.status.as_str() {
                "IDENTIFIED" => IncidentStatus::Identified,
                "MONITORING" => IncidentStatus::Monitoring,
                "RESOLVED" => IncidentStatus::Resolved,
                _ => IncidentStatus::Investigating,
            },
            impact: match incident.impact.as_str() {
                "MAJOROUTAGE" => IncidentImpact::Critical,
                "PARTIALOUTAGE" => IncidentImpact::Major,
                "UNDERMAINTENANCE" => IncidentImpact::Maintenance,
                _ => IncidentImpact::Minor,
            },
            updated_at: incident.updated_at.or(incident.updated).unwrap_or_default(),
            id: incident.id,
            name: incident.name,
            url: incident.url,
        });
    }
    let maintenance = maintenance.filter(|maintenance| maintenance.status == MaintenanceStatus::InProgress)?;
    Some(StatusPageIncident {
        id: maintenance.id.clone(),
        name: maintenance.name.clone(),
        status: IncidentStatus::Investigating,
        impact: IncidentImpact::Maintenance,
        url: maintenance.url.clone(),
        updated_at: maintenance.start.clone(),
    })
}

/// `consecutive_failures` is at least 1.
pub fn compute_retry_delay(consecutive_failures: usize) -> f64 {
    let index = consecutive_failures.clamp(1, STATUS_PAGE_RETRY_DELAYS_MS.len()) - 1;
    STATUS_PAGE_RETRY_DELAYS_MS.get(index).copied().unwrap_or(STATUS_PAGE_POLL_INTERVAL_MS)
}

/// `random` lies between 0 and 1.
pub fn compute_poll_delay(maintenance: Option<&StatusPageMaintenance>, now: f64, random: f64) -> f64 {
    let scheduled = maintenance.filter(|maintenance| maintenance.status == MaintenanceStatus::Scheduled);
    let start = scheduled.and_then(|one| serde_json::from_value::<When>(Value::String(one.start.to_string())).ok());
    if let Some(until_start) = start.map(|start| start.ms() - now).filter(|until| until.is_finite()) {
        if until_start <= 0.0 {
            return POLL_MIN_DELAY_MS;
        }
        if until_start < STATUS_PAGE_POLL_INTERVAL_MS {
            return POLL_MIN_DELAY_MS.max(until_start + POLL_AFTER_MAINTENANCE_START_MS);
        }
    }
    STATUS_PAGE_POLL_INTERVAL_MS + random * STATUS_PAGE_POLL_JITTER_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_on_now_comes_first() {
        let json = r#"{"page":{"status":"UP"},"activeIncidents":[{"id":"1","status":"RESOLVED"},{"id":"2","name":"Down","status":"IDENTIFIED",
            "impact":"MAJOROUTAGE","url":"u","updated":"then"}],"activeMaintenances":[
            {"id":"a","status":"COMPLETED","start":"2026-01-01T00:00:00.000Z","duration":5},
            {"id":"b","status":"NOTSTARTEDYET","start":"2026-01-01T00:00:00.000Z","duration":"60 min"},
            {"id":"c","status":"INPROGRESS","start":"2026-01-01T00:00:00.000Z","duration":"x"},
            {"id":"d","status":"INPROGRESS","start":"2026-01-01T00:00:00.000Z","duration":"30"}]}"#;
        let summary = read_summary(json).unwrap();
        let maintenance = select_active_status_page_maintenance(&summary.active_maintenances);
        assert_eq!(maintenance.as_ref().map(|one| (one.id.as_str(), one.duration_minutes)), Some(("d", 30)));
        let incident = incident_of(summary.active_incident, maintenance.as_ref()).unwrap();
        assert_eq!((incident.id.as_str(), incident.impact, incident.updated_at.as_str()), ("2", IncidentImpact::Critical, "then"));
        assert_eq!(incident_of(None, maintenance.as_ref()).unwrap().impact, IncidentImpact::Maintenance);
        assert!(read_summary("[]").is_none() && read_summary("{}").is_none() && read_summary("<html>").is_none());
        assert_eq!(read_component_maintenances(r#"{"components":[{},{"activeMaintenances":[{"id":"z"}]}]}"#).len(), 1);

        let soon = select_active_status_page_maintenance(&summary.active_maintenances[1..2]);
        let start = 1_767_225_600_000.0;
        assert_eq!(compute_poll_delay(soon.as_ref(), start + 1.0, 0.0), 10_000.0);
        assert_eq!(compute_poll_delay(soon.as_ref(), start - 20_000.0, 0.0), 25_000.0);
        assert_eq!(compute_poll_delay(soon.as_ref(), start - 90_000.0, 1.0), 75_000.0);
        assert_eq!((compute_retry_delay(1), compute_retry_delay(9)), (60_000.0, 1_800_000.0));
    }
}
