//! Why a message waits: Relay's send waits (`network::SendWait` in the
//! client) as the page's answer and event. The wording is the classic
//! window's (`conversation_readiness_ui::wait_text`); keep the two the same.
use crate::Response;
use serde_json::{json, Value};

/// A send wait by the name the page gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    DeviceApproval,
    KeyRotation,
    KeyUpdates,
    PeerUnavailable,
    KeyChangeReview,
}

/// The event topic the page listens on for waits.
pub const TOPIC: &str = "messaging.sendWait";

impl Wait {
    pub fn code(self) -> &'static str {
        match self {
            Wait::DeviceApproval => "device_approval",
            Wait::KeyRotation => "key_rotation",
            Wait::KeyUpdates => "key_updates",
            Wait::PeerUnavailable => "peer_unavailable",
            Wait::KeyChangeReview => "key_change_review",
        }
    }

    /// One short explanation and the next step. Only a direct message names
    /// a person (`peer`).
    pub fn text(self, peer: Option<&str>) -> (String, String) {
        let (headline, next): (&str, &str) = match (self, peer) {
            (Wait::KeyChangeReview, Some(name)) => {
                return (
                    format!("{name}'s security code changed."),
                    format!("You verified {name} before, so Relay waits for you. Accept the new code, or compare it with {name} first. Your message is kept."),
                )
            }
            (Wait::PeerUnavailable, Some(name)) => {
                return (
                    format!("{name}'s Relay isn't ready for encrypted messages yet."),
                    format!("It is set up automatically the next time {name} opens Relay. Your message is kept; send it again afterwards."),
                )
            }
            (Wait::DeviceApproval, Some(name)) => {
                return (
                    format!("Setting up encryption with {name}."),
                    format!("{name}'s Relay adds this device automatically while it is online. Your message is kept; send it again in a moment."),
                )
            }
            (Wait::KeyChangeReview, None) => (
                "Someone's security code changed.",
                "You verified this person before, so Relay waits for you. Accept the new code in Encryption, or compare it with them first. Your message is kept.",
            ),
            (Wait::PeerUnavailable, None) => (
                "The other person's Relay isn't ready for encrypted messages yet.",
                "It is set up automatically the next time they open Relay. Your message is kept; send it again afterwards.",
            ),
            (Wait::DeviceApproval, None) => (
                "Setting up encryption for this device.",
                "The person who manages this conversation's keys adds it automatically while they are online. Your message is kept; send it again in a moment.",
            ),
            (Wait::KeyRotation, _) => (
                "This conversation's keys are being replaced.",
                "A device left or got a new security code. The person who manages its keys finishes this while they are online. Your message is kept.",
            ),
            (Wait::KeyUpdates, _) => (
                "This conversation has key updates waiting.",
                "Relay loads them now. Your message is kept; send it again in a moment.",
            ),
        };
        (headline.into(), next.into())
    }

    /// Others finish this by themselves while they are online: Relay waits and
    /// sends the message then.
    pub fn passes(self) -> bool {
        matches!(
            self,
            Wait::DeviceApproval | Wait::KeyRotation | Wait::KeyUpdates
        )
    }

    /// The answer to the held-back send: Fluxer marks the message failed
    /// (it can be sent again), and the `relay` object says why.
    pub fn response(self, peer: Option<&str>) -> Response {
        let (headline, next) = self.text(peer);
        let mut response = Response::error(400, "RELAY_SEND_WAITING", &headline);
        response.body["relay"] = json!({"wait": self.code(), "next": next});
        response
    }

    /// The `messaging.sendWait` event for the conversation's channel.
    pub fn event(self, channel_id: &str, peer: Option<&str>) -> Value {
        let (headline, mut next) = self.text(peer);
        if let Some((why, _)) = next
            .split_once(" Your message is kept")
            .filter(|_| self.passes())
        {
            next = format!("{why} Your message is sent as soon as that is done.");
        }
        json!({
            "kind": "event",
            "topic": TOPIC,
            "value": {
                "channel_id": channel_id,
                "wait": self.code(),
                "headline": headline,
                "next": next,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_answers_the_send_and_tells_the_page_why() {
        let response = Wait::KeyChangeReview.response(Some("bob"));
        assert_eq!(response.status, 400);
        assert_eq!(response.body["code"], "RELAY_SEND_WAITING");
        assert_eq!(response.body["message"], "bob's security code changed.");
        assert_eq!(response.body["relay"]["wait"], "key_change_review");
        let event = Wait::KeyRotation.event("123", None);
        assert_eq!(event["topic"], TOPIC);
        assert_eq!(event["value"]["channel_id"], "123");
        assert!(event["value"]["next"]
            .as_str()
            .unwrap()
            .ends_with("Your message is sent as soon as that is done."));
        assert_eq!(
            event["value"]["headline"],
            "This conversation's keys are being replaced."
        );
    }
}
