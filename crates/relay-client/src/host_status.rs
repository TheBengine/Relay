//! Validation and plain-language formatting for the server's `/api/hosting` view.
//!
//! Everything shown comes from `/api/hosting`. A dimension no machine has
//! measured is shown as "Not measured", never as a guess. Colour is always
//! paired with a word.
use crate::network::CommandOrigin;
use relay_protocol::hosting::{
    self, CandidateState, CandidateView, HostRole, HostingView, Verdict,
};
use serde_json::Value;

/// An answer is shown only if it is a valid host view for this community and
/// account. Anything else is a failure the member can act on.
pub(crate) fn validate(
    data: &Value,
    origin: &CommandOrigin,
    instance_id: &str,
) -> Result<HostingView, String> {
    if let Some(schema) = data.get("schema").and_then(Value::as_u64) {
        if schema != u64::from(hosting::SCHEMA) {
            return Err("This server uses a different version of the host settings than this Relay understands. Update Relay and try again.".into());
        }
    }
    let view: HostingView = serde_json::from_value(data.clone())
        .map_err(|_| "The server's answer could not be read.".to_string())?;
    if view.schema != hosting::SCHEMA {
        return Err("This server uses a different version of the host settings than this Relay understands. Update Relay and try again.".into());
    }
    if view.you != origin.user_id {
        return Err("The answer was meant for a different account.".into());
    }
    if view.active_host.instance_id != instance_id {
        return Err("The answer came from a different server session than this connection. Refresh and try again.".into());
    }
    Ok(view)
}

pub(crate) fn state_word(state: CandidateState) -> &'static str {
    match state {
        CandidateState::Pending => "Waiting for an answer",
        CandidateState::Approved => "Approved",
        CandidateState::Declined => "Declined",
        CandidateState::Revoked => "Withdrawn",
    }
}

/// One line per offered role, saying who must act next.
pub(crate) fn role_status(view: &CandidateView, role: HostRole) -> String {
    let candidate = &view.candidate;
    if candidate.holds(role) {
        format!("{}: approved", role.label())
    } else if candidate.waiting_for_acceptance().contains(&role) {
        format!("{}: waiting for {} to accept", role.label(), view.name)
    } else {
        format!("{}: not active", role.label())
    }
}

pub(crate) fn takeover_verdict(status: &hosting::TakeoverStatus) -> Verdict {
    use hosting::TakeoverState as S;
    match status.state {
        S::CopyUpToDate | S::ProtectedHost | S::TookOver => Verdict::Green,
        S::NotSetUp => Verdict::Unknown,
        _ if status.is_problem() => Verdict::Red,
        _ => Verdict::Yellow,
    }
}

/// One plain line per machine: rank, name, score, what was measured, and
/// whether it hosts now or is the preferred host. No colour carries meaning.
pub(crate) fn host_ranking_lines(ranking: &[relay_protocol::hosting::RankedMachine]) -> Vec<String> {
    ranking
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let mut tags = Vec::new();
            if m.hosting {
                tags.push("hosting now");
            }
            if m.preferred {
                tags.push("preferred");
            }
            let tags = if tags.is_empty() {
                String::new()
            } else {
                format!(" ({})", tags.join(", "))
            };
            match m.points {
                Some(points) => format!("{}. {}{tags}: {points} of 100. {}", i + 1, m.name, m.reasons),
                None => format!("{}. {}{tags}: {}", i + 1, m.name, m.reasons),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use relay_protocol::host_switch as hosting_switch;
    use relay_protocol::hosting::{RankedMachine, Roster};
    use serde_json::json;

    const INSTANCE: &str = "instance-1";

    fn origin() -> CommandOrigin {
        CommandOrigin {
            url: "http://127.0.0.1:4580".into(),
            server_id: "server-1".into(),
            user_id: "bo".into(),
        }
    }

    fn reply(schema: u64, you: &str, instance: &str, revision: u64) -> Value {
        json!({
            "schema": schema,
            "revision": revision,
            "active_host": {"name": "Hosts", "instance_id": instance},
            "abilities": {"planned_handover": false, "unexpected_takeover": false},
            "you": you,
            "can_manage": false,
            "candidates": []
        })
    }

    fn good(revision: u64) -> Value {
        reply(1, "bo", INSTANCE, revision)
    }

    fn view_of(roster: &Roster, user: &str) -> CandidateView {
        CandidateView {
            candidate: roster.candidate(user).unwrap().clone(),
            name: "Bo".into(),
            assessments: Vec::new(),
        }
    }

    #[test]
    fn the_page_says_who_has_to_act_next() {
        let mut roster = Roster::default();
        roster
            .offer(
                "bo",
                &[HostRole::Replica, HostRole::VoiceGateway],
                "anna",
                1,
            )
            .unwrap();
        let waiting = view_of(&roster, "bo");
        assert_eq!(state_word(waiting.candidate.state), "Waiting for an answer");
        assert_eq!(
            role_status(&waiting, HostRole::Replica),
            "Data copy: waiting for Bo to accept"
        );
        roster.respond("bo", &[HostRole::Replica], 2).unwrap();
        let approved = view_of(&roster, "bo");
        assert_eq!(
            role_status(&approved, HostRole::Replica),
            "Data copy: approved"
        );
        assert_eq!(
            role_status(&approved, HostRole::VoiceGateway),
            "Voice gateway: waiting for Bo to accept"
        );
        roster.revoke("bo", 3).unwrap();
        let revoked = view_of(&roster, "bo");
        assert_eq!(state_word(revoked.candidate.state), "Withdrawn");
        assert_eq!(
            role_status(&revoked, HostRole::Replica),
            "Data copy: not active"
        );
    }

    #[test]
    fn takeover_status_is_explicit_and_older_servers_read_as_not_set_up() {
        let view: HostingView = serde_json::from_value(good(1)).unwrap();
        assert_eq!(view.takeover.state, hosting::TakeoverState::NotSetUp);
        assert_eq!(takeover_verdict(&view.takeover), Verdict::Unknown);
        assert_eq!(view.switching.mode, hosting_switch::SwitchMode::KeepCurrent);
        assert!(view.outage.is_empty());
        assert!(view.takeover_setup.is_empty());
        let mut value = good(1);
        value["takeover"] = json!({"state": "copy_up_to_date", "term": 3, "votes": 0});
        let view: HostingView = serde_json::from_value(value).unwrap();
        assert_eq!(view.takeover.text(), "Data copy up to date");
        assert_eq!(takeover_verdict(&view.takeover), Verdict::Green);
        let stale = hosting::TakeoverStatus {
            state: hosting::TakeoverState::CopyOutOfDate,
            ..Default::default()
        };
        assert_eq!(stale.text(), "Can't take over: copy is out of date");
        assert_eq!(takeover_verdict(&stale), Verdict::Red);
    }

    #[test]
    fn malformed_or_mismatched_views_are_rejected() {
        for junk in [
            json!({"nonsense": 1}),
            json!([1, 2]),
            json!("text"),
            Value::Null,
        ] {
            assert_eq!(
                validate(&junk, &origin(), INSTANCE).unwrap_err(),
                "The server's answer could not be read."
            );
        }
        for (bad, expected) in [
            (reply(2, "bo", INSTANCE, 9), "different version of the host settings"),
            (reply(0, "bo", INSTANCE, 9), "different version of the host settings"),
            (reply(1, "clara", INSTANCE, 9), "different account"),
            (reply(1, "bo", "instance-2", 9), "different server session"),
        ] {
            let err = validate(&bad, &origin(), INSTANCE).unwrap_err();
            assert!(err.contains(expected), "{err}");
        }
        assert_eq!(validate(&good(6), &origin(), INSTANCE).unwrap().revision, 6);
    }

    #[test]
    fn every_verdict_has_its_own_word_so_colour_is_never_alone() {
        let words: std::collections::HashSet<_> = [
            Verdict::Green,
            Verdict::Yellow,
            Verdict::Red,
            Verdict::Unknown,
        ]
        .into_iter()
        .map(|v| v.word())
        .collect();
        assert_eq!(words.len(), 4);
    }

    #[test]
    fn the_ranking_reads_as_plain_lines() {
        let ranking = vec![
            RankedMachine {
                name: "Bo's PC".into(),
                points: Some(92),
                reasons: "upload 40 Mbit/s (19.8x what 8 people need), processor 80% free".into(),
                hosting: false,
                preferred: true,
            },
            RankedMachine {
                name: "This host (Home)".into(),
                points: None,
                reasons: "Not measured yet: upload.".into(),
                hosting: true,
                preferred: false,
            },
        ];
        assert_eq!(
            host_ranking_lines(&ranking),
            vec![
                "1. Bo's PC (preferred): 92 of 100. upload 40 Mbit/s (19.8x what 8 people need), processor 80% free".to_string(),
                "2. This host (Home) (hosting now): Not measured yet: upload.".to_string(),
            ]
        );
    }

    #[test]
    fn the_hosts_panel_no_longer_claims_that_hosts_copy_data_or_route_voice() {
        let source = include_str!("fluxer_bridge/relay_only_hosts.rs");
        assert!(!source.contains(concat!("keep copies or ", "relay voice")));
        assert!(!source.contains(concat!("\"Approved", " hosts\"")));
    }
}
