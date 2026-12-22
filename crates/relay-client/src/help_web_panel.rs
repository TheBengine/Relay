//! "Help > Getting started" (panel `help`, row R62): four short topics with
//! steps and buttons that open the corresponding flows or settings tabs.

use crate::relay_web::panel::{Action, Block, Section, Variant};

/// What the viewer can do now; decides which steps and buttons apply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HelpViewer {
    signed_in: bool,
    can_invite: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum HelpAction {
    InviteFriends,
    JoinFriends,
    OpenEncryption,
    KeyboardShortcuts,
}

impl HelpAction {
    fn label(self) -> &'static str {
        match self {
            Self::InviteFriends => "Invite friends",
            Self::JoinFriends => "Join with an invitation",
            Self::OpenEncryption => "Open Encryption",
            Self::KeyboardShortcuts => "Keyboard shortcuts",
        }
    }
}

struct Topic {
    title: &'static str,
    steps: Vec<&'static str>,
    more: &'static str,
    action: Option<HelpAction>,
}

fn topics(viewer: HelpViewer) -> [Topic; 4] {
    let host = if !viewer.signed_in {
        Topic {
            title: "Host a server and invite friends",
            steps: vec![
                "On the start screen, choose Host a server on this PC.",
                "Create your account for the new server.",
                "Relay then opens Invite friends so you can send an invitation.",
            ],
            more: "Your server runs on this PC, so keep Relay open while friends use it. The Invite friends guide explains how friends reach it and lets you copy the invitation.",
            action: None,
        }
    } else if viewer.can_invite {
        Topic {
            title: "Host a server and invite friends",
            steps: vec![
                "Choose Invite friends.",
                "Copy the invitation and send it in any chat.",
                "Your friend chooses Join with an invitation in Relay and pastes it.",
            ],
            more: "A server you host runs on this PC, so keep Relay open while friends use it. The Invite friends guide explains how friends reach it.",
            action: Some(HelpAction::InviteFriends),
        }
    } else {
        Topic {
            title: "Host a server and invite friends",
            steps: vec![
                "This account cannot invite people to this server.",
                "Ask the host or an admin for an invitation to share.",
                "Friends you invite then choose Join with an invitation in Relay and paste it.",
            ],
            more: "The host decides who may invite. Your own server runs on your PC while Relay is open.",
            action: None,
        }
    };
    let join = Topic {
        title: "Join a friend's server",
        steps: vec![
            "Ask your friend for an invitation. It starts with relay://join.",
            if viewer.signed_in {
                "Choose Join with an invitation and paste the invitation."
            } else {
                "On the start screen, choose Join with an invitation and paste the invitation."
            },
            "Relay checks the server, then you create your own account there.",
        ],
        more: "You do not need to start a server to join. If the invitation does not work, ask your friend for a new one.",
        action: viewer.signed_in.then_some(HelpAction::JoinFriends),
    };
    let encryption = Topic {
        title: "Encryption and confirming devices",
        steps: if viewer.signed_in {
            vec![
                "Open Encryption and choose Verify next to the person to see their devices.",
                "Get their security code or verification card through a contact you already trust, and paste it.",
                "When it matches their device, choose Approve device.",
            ]
        } else {
            vec![
                "Friends messages and calls, and servers with encryption on, are end-to-end encrypted.",
                "After you sign in, Encryption shows the devices to confirm.",
            ]
        },
        more: "Verify only opens the person's devices; nothing is approved until you choose Approve device, and a name alone does not prove who someone is. When someone gets a new device, check the new security code with them again. An earlier approval does not cover a replacement device.",
        action: viewer.signed_in.then_some(HelpAction::OpenEncryption),
    };
    let shortcuts = Topic {
        title: "Keyboard shortcuts",
        steps: vec![
            "Ctrl + K finds a conversation.",
            "Ctrl + F searches message history.",
            "Esc closes settings or a dialog.",
        ],
        more: "The push-to-talk key is under Voice & video.",
        action: Some(HelpAction::KeyboardShortcuts),
    };
    [host, join, encryption, shortcuts]
}

/// One section per topic.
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

    fn help_actions(viewer: HelpViewer) -> Vec<HelpAction> {
        topics(viewer).iter().filter_map(|topic| topic.action).collect()
    }

    const SIGNED_OUT: HelpViewer = HelpViewer { signed_in: false, can_invite: false };
    const MEMBER: HelpViewer = HelpViewer { signed_in: true, can_invite: false };
    const HOST: HelpViewer = HelpViewer { signed_in: true, can_invite: true };

    #[test]
    fn actions_match_what_the_viewer_can_do() {
        use HelpAction::*;
        assert_eq!(help_actions(SIGNED_OUT), [KeyboardShortcuts]);
        assert_eq!(help_actions(MEMBER), [JoinFriends, OpenEncryption, KeyboardShortcuts]);
        assert_eq!(help_actions(HOST), [InviteFriends, JoinFriends, OpenEncryption, KeyboardShortcuts]);
    }

    #[test]
    fn every_topic_is_short_and_names_existing_buttons() {
        for viewer in [SIGNED_OUT, MEMBER, HOST] {
            for topic in topics(viewer) {
                assert!((2..=3).contains(&topic.steps.len()), "{}", topic.title);
                for text in topic.steps.iter().chain([&topic.more]) {
                    let lower = text.to_lowercase();
                    for promise in ["iroh", "automatic", "update", "without a code", "qr"] {
                        assert!(!lower.contains(promise), "{text}");
                    }
                }
            }
        }
        let host = topics(HOST);
        assert!(host[0].steps[0].contains(HelpAction::InviteFriends.label()));
        assert!(topics(MEMBER)[1].steps[1].contains(HelpAction::JoinFriends.label()));
        assert!(topics(SIGNED_OUT)[0].steps[0].contains("Host a server on this PC"));
        assert!(topics(MEMBER)[0].steps[1].contains("Ask the host"));
        let encryption = &topics(MEMBER)[2];
        assert!(encryption.steps.last().unwrap().contains("Approve device"));
        assert!(encryption.steps.iter().any(|step| step.contains("trust")));
        assert!(encryption.more.contains("nothing is approved until you choose Approve device"));
        assert!(topics(SIGNED_OUT)[2].steps[0].contains("servers with encryption on"));
    }

    #[test]
    fn four_topics_with_steps_and_buttons() {
        let sections = getting_started(true, false);
        assert_eq!(sections.len(), 4);
        assert!(sections.iter().all(|s| !s.blocks.is_empty()));
        let json = serde_json::to_value(&sections).unwrap().to_string();
        assert!(json.contains("Ask the host"));
        assert!(json.contains("\"opens_tab\":\"keybinds\""));
    }
}
