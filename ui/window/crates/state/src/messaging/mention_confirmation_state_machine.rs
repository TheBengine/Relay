// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MentionConfirmationStateMachine.ts

use base::{Id, Str};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MentionType {
    Everyone,
    Here,
    Role,
}

impl MentionType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "@everyone",
            Self::Here => "@here",
            Self::Role => "role",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MentionConfirmationInfo {
    pub mention_type: MentionType,
    pub member_count: u32,
    pub content: Str,
    pub source_content: Str,
    pub tts: bool,
    pub role_id: Option<Id>,
    pub role_name: Option<Str>,
}

#[derive(Clone, Debug)]
pub enum MentionConfirmationEvent {
    Requested { info: MentionConfirmationInfo, current_source_content: Str },
    ComposerChanged { source_content: Str },
    Confirmed,
    Dismissed,
    Reset,
}

/// Also `MentionConfirmationSnapshot` of the source: it is visible while something is pending.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MentionConfirmationModel {
    pub visible: bool,
    pub pending: Option<Rc<MentionConfirmationInfo>>,
}
pub type MentionConfirmationSnapshot = MentionConfirmationModel;

pub fn create_mention_confirmation_snapshot() -> MentionConfirmationSnapshot {
    MentionConfirmationSnapshot::default()
}

pub fn transition_mention_confirmation_snapshot(
    snapshot: &MentionConfirmationSnapshot,
    event: MentionConfirmationEvent,
) -> MentionConfirmationSnapshot {
    match event {
        MentionConfirmationEvent::Requested { info, current_source_content } if info.source_content == current_source_content => {
            MentionConfirmationSnapshot { visible: true, pending: Some(Rc::new(info)) }
        }
        MentionConfirmationEvent::Requested { .. } => snapshot.clone(),
        MentionConfirmationEvent::ComposerChanged { source_content }
            if snapshot.pending.as_ref().is_some_and(|pending| pending.source_content == source_content) =>
        {
            snapshot.clone()
        }
        _ => MentionConfirmationSnapshot::default(),
    }
}

pub fn select_mention_confirmation_model(snapshot: &MentionConfirmationSnapshot) -> MentionConfirmationModel {
    snapshot.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_as_long_as_the_text_is_the_same() {
        let info = |text: &'static str| MentionConfirmationInfo {
            mention_type: MentionType::Everyone,
            member_count: 90,
            content: text.into(),
            source_content: text.into(),
            tts: false,
            role_id: None,
            role_name: None,
        };
        let start = create_mention_confirmation_snapshot();
        let ask = |snapshot: &_, text, now: &'static str| {
            let event = MentionConfirmationEvent::Requested { info: info(text), current_source_content: now.into() };
            transition_mention_confirmation_snapshot(snapshot, event)
        };
        let changed = |snapshot: &_, now: &'static str| {
            transition_mention_confirmation_snapshot(snapshot, MentionConfirmationEvent::ComposerChanged { source_content: now.into() })
        };
        assert!(!ask(&start, "@everyone", "@everyone!").visible);
        let shown = ask(&start, "@everyone", "@everyone");
        assert!(shown.visible);
        assert_eq!(ask(&shown, "b", "c"), shown);
        assert_eq!(changed(&shown, "@everyone"), shown);
        assert_eq!(changed(&shown, "@everyone!"), start);
        assert_eq!(transition_mention_confirmation_snapshot(&shown, MentionConfirmationEvent::Confirmed), start);
    }
}
