#![allow(dead_code)] // Wired by the relay-web window, which is not built yet.
//! "Help > Getting started" for the new UI (panel `help`, row R62): the same
//! four topics as the egui page, for the same viewer. Buttons open the same
//! flows (invite, join) or tabs (Encryption, Keybinds).

use super::{topics, HelpAction, HelpViewer};
use crate::relay_web::panel::{Action, Block, Section, Variant};

/// One section per topic. `signed_in` and `can_invite` as in `help_viewer`.
pub(crate) fn getting_started(signed_in: bool, can_invite: bool) -> Vec<Section> {
    let viewer = HelpViewer { signed_in, can_invite };
    topics(viewer)
        .into_iter()
        .enumerate()
        .map(|(index, topic)| {
            let mut section = Section::new(&format!("relay-help-topic-{index}"), topic.title, None);
            for (step, text) in topic.steps.iter().enumerate() {
                section.blocks.push(Block::Text { text: format!("{}. {text}", step + 1) });
            }
            section.blocks.push(Block::Note { text: topic.more.to_owned() });
            if let Some(action) = topic.action {
                let button = Action::new(&format!("{action:?}"), action.label(), Variant::Secondary);
                section.actions.push(match action {
                    HelpAction::InviteFriends => button.opens_flow("invite").enabled(viewer.can_invite),
                    HelpAction::JoinFriends => button.opens_flow("join").enabled(viewer.signed_in),
                    HelpAction::OpenEncryption => button.opens_tab("relay_encryption").enabled(viewer.signed_in),
                    HelpAction::KeyboardShortcuts => button.opens_tab("keybinds"),
                });
            }
            section
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_topics_with_the_egui_steps_and_buttons() {
        let sections = getting_started(true, false);
        assert_eq!(sections.len(), 4);
        assert!(sections.iter().all(|s| !s.blocks.is_empty()));
        let json = serde_json::to_value(&sections).unwrap().to_string();
        assert!(json.contains("Ask the host"));
        assert!(json.contains("\"opens_tab\":\"keybinds\""));
    }
}
