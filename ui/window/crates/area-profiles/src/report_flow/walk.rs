// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/report_flow/ReportFlowWalk.ts

//! The way somebody takes through the questions. Every step gives a new walk.

use base::Str;
use state::app::report_flow_commands::{ReportFlowOutcome, ReportFlowResponse, ReportFlowScreen, ReportFlowStep};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Screen,
    Summary,
    Notice,
    Thanks,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScreenKind {
    Choice,
    Checklist,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Walk {
    pub steps: Vec<ReportFlowStep>,
    pub screen_id: Str,
    pub phase: Phase,
    pub notice_id: Option<Str>,
    pub report_sent: bool,
    /// What is ticked on each checklist.
    pub drafts: HashMap<Str, HashSet<Str>>,
    pub direction: i32,
}

pub fn screen_kind(screen: &ReportFlowScreen) -> ScreenKind {
    match (&screen.checklist, &screen.next_screen_id) {
        (Some(_), _) => ScreenKind::Checklist,
        (None, Some(_)) => ScreenKind::Info,
        (None, None) => ScreenKind::Choice,
    }
}

pub fn screen_of<'a>(flow: &'a ReportFlowResponse, screen_id: &str) -> Option<&'a ReportFlowScreen> {
    flow.screens.iter().find(|screen| &*screen.id == screen_id)
}

impl Walk {
    pub fn start(flow: &ReportFlowResponse) -> Self {
        Self {
            steps: Vec::new(),
            screen_id: flow.start_screen_id.clone(),
            phase: Phase::Screen,
            notice_id: None,
            report_sent: false,
            drafts: HashMap::new(),
            direction: 1,
        }
    }

    fn screen<'a>(&self, flow: &'a ReportFlowResponse) -> Option<&'a ReportFlowScreen> {
        screen_of(flow, &self.screen_id).filter(|_| self.phase == Phase::Screen)
    }

    fn with_outcome(mut self, step: ReportFlowStep, outcome: &ReportFlowOutcome) -> Self {
        match &*outcome.kind {
            "screen" => {
                let Some(screen_id) = &outcome.screen_id else { return self };
                self.steps.push(step);
                self.screen_id = screen_id.clone();
            }
            "submit" => {
                self.steps.push(step);
                self.phase = Phase::Summary;
            }
            "end" if outcome.notice_id.is_some() => {
                self.phase = Phase::Notice;
                self.notice_id = outcome.notice_id.clone();
            }
            "end" => {
                self.phase = Phase::Thanks;
                self.report_sent = false;
            }
            _ => return self,
        }
        self.direction = 1;
        self
    }

    pub fn choose(self, flow: &ReportFlowResponse, option_id: &str) -> Self {
        let Some(screen) = self.screen(flow) else { return self };
        let Some(option) = screen.options.iter().find(|option| &*option.id == option_id) else { return self };
        if screen_kind(screen) == ScreenKind::Info && &*option.outcome.kind != "link" {
            return self;
        }
        let step = ReportFlowStep { screen_id: screen.id.clone(), option_id: Some(option.id.clone()), item_ids: None };
        self.with_outcome(step, &option.outcome)
    }

    pub fn toggle(mut self, flow: &ReportFlowResponse, item_id: &str) -> Self {
        let Some(screen) = self.screen(flow) else { return self };
        let Some(checklist) = &screen.checklist else { return self };
        let Some(item) = checklist.items.iter().find(|item| &*item.id == item_id) else { return self };
        let checked = self.drafts.entry(screen.id.clone()).or_default();
        if !checked.remove(&item.id) {
            checked.insert(item.id.clone());
        }
        self
    }

    pub fn checked(&self, screen_id: &Str) -> HashSet<Str> {
        self.drafts.get(screen_id).cloned().unwrap_or_default()
    }

    pub fn can_continue_checklist(&self, flow: &ReportFlowResponse) -> bool {
        let Some(screen) = self.screen(flow) else { return false };
        let enough = |minimum: u32| self.checked(&screen.id).len() >= minimum as usize;
        screen.checklist.as_ref().is_some_and(|checklist| enough(checklist.min_checked))
    }

    /// The "Next" button, of a checklist or of a screen that only tells something.
    pub fn next(mut self, flow: &ReportFlowResponse) -> Self {
        let Some(screen) = self.screen(flow) else { return self };
        if let Some(checklist) = &screen.checklist {
            if !self.can_continue_checklist(flow) {
                return self;
            }
            let checked = self.checked(&screen.id);
            let items = checklist.items.iter().map(|item| item.id.clone()).filter(|id| checked.contains(id));
            let step = ReportFlowStep { screen_id: screen.id.clone(), option_id: None, item_ids: Some(items.collect()) };
            return self.with_outcome(step, &checklist.outcome);
        }
        let Some(next) = &screen.next_screen_id else { return self };
        self.steps.push(ReportFlowStep { screen_id: screen.id.clone(), ..Default::default() });
        self.screen_id = next.clone();
        self.direction = 1;
        self
    }

    pub fn can_go_back(&self) -> bool {
        matches!(self.phase, Phase::Screen | Phase::Summary) && !self.steps.is_empty()
    }

    pub fn back(mut self) -> Self {
        if !self.can_go_back() {
            return self;
        }
        let Some(last) = self.steps.pop() else { return self };
        if let Some(items) = last.item_ids {
            self.drafts.insert(last.screen_id.clone(), items.into_iter().collect());
        }
        self.screen_id = last.screen_id;
        self.phase = Phase::Screen;
        self.direction = -1;
        self
    }

    pub fn sent(mut self) -> Self {
        if self.phase == Phase::Summary {
            self.phase = Phase::Thanks;
            self.report_sent = true;
            self.direction = 1;
        }
        self
    }

    pub fn is_urgent(&self, flow: &ReportFlowResponse) -> bool {
        self.steps.iter().any(|step| screen_of(flow, &step.screen_id).is_some_and(|screen| screen.urgent))
    }

    pub fn step_key(&self) -> Str {
        let phase = match self.phase {
            Phase::Screen => "screen",
            Phase::Summary => "summary",
            Phase::Notice => "notice",
            Phase::Thanks => "thanks",
        };
        let notice = self.notice_id.as_deref().unwrap_or_default();
        format!("{phase}:{}:{}:{notice}", self.steps.len(), self.screen_id).into()
    }
}

/// What was answered, as the summary lists it.
pub fn answer_labels(flow: &ReportFlowResponse, steps: &[ReportFlowStep]) -> Vec<Str> {
    let mut labels = Vec::new();
    for step in steps {
        let Some(screen) = screen_of(flow, &step.screen_id) else { continue };
        if let Some(chosen) = &step.option_id {
            labels.extend(screen.options.iter().find(|option| option.id == *chosen).map(|option| option.label.clone()));
        } else if let (Some(ticked), Some(checklist)) = (&step.item_ids, &screen.checklist) {
            labels.extend(checklist.items.iter().filter(|item| ticked.contains(&item.id)).map(|item| item.label.clone()));
        }
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow() -> ReportFlowResponse {
        let outcome = |kind: &str, screen: Option<&str>| serde_json::json!({ "type": kind, "screen_id": screen });
        serde_json::from_value(serde_json::json!({
            "start_screen_id": "start",
            "screens": [
                { "id": "start", "options": [
                    { "id": "spam", "label": "Spam", "outcome": outcome("submit", None) },
                    { "id": "harm", "label": "Harm", "outcome": outcome("screen", Some("which")) },
                    { "id": "dislike", "label": "I don't like it", "outcome": outcome("end", None) },
                ]},
                { "id": "which", "urgent": true, "checklist": {
                    "min_checked": 1, "outcome": outcome("submit", None),
                    "items": [{ "id": "a", "label": "A" }, { "id": "b", "label": "B" }],
                }},
            ],
        }))
        .expect("a flow")
    }

    #[test]
    fn a_way_through_a_checklist_and_back() {
        let flow = flow();
        let walk = Walk::start(&flow).choose(&flow, "harm");
        assert!(!walk.can_continue_checklist(&flow));
        assert_eq!(walk.clone().next(&flow), walk);
        let summary = walk.toggle(&flow, "b").toggle(&flow, "a").next(&flow);
        assert_eq!(summary.phase, Phase::Summary);
        assert!(summary.is_urgent(&flow));
        assert_eq!(answer_labels(&flow, &summary.steps), ["Harm", "A", "B"]);
        let back = summary.clone().back();
        assert_eq!((back.phase, back.direction, back.checked(&"which".into()).len()), (Phase::Screen, -1, 2));
        assert_eq!(&*back.back().screen_id, "start");
        assert!(summary.sent().report_sent);
    }

    #[test]
    fn an_end_without_a_report() {
        let flow = flow();
        let walk = Walk::start(&flow).choose(&flow, "dislike");
        assert_eq!((walk.phase, walk.report_sent, walk.can_go_back()), (Phase::Thanks, false, false));
        assert_eq!(&*walk.step_key(), "thanks:0:start:");
    }
}
