// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/guild_admin/{RelayGuildAdmin.ts,RelayKindMark.tsx}

//! What the screens may offer in a Relay community, beyond what the permission bits say.
//! `relayOffers(..)` is always false in the source, so what stands behind it is not carried over.

use crate::guilds;
use crate::slots::{self, Toast};
use base::perm::Permissions;
use base::{tr, Id, Str};
use host::http;
use host::relay::{self, RelayError};
use serde_json::{json, Value};
use view::Callback;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayKind {
    Encrypted,
    Open,
}

pub fn relay_kind(guild: Id) -> Option<RelayKind> {
    let guild = guilds().get_guild(guild)?;
    if guild.has_feature("RELAY_ENCRYPTED") {
        Some(RelayKind::Encrypted)
    } else {
        guild.has_feature("RELAY_OPEN").then_some(RelayKind::Open)
    }
}

impl RelayKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Encrypted => "End-to-end encrypted",
            Self::Open => "Not end-to-end encrypted",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Self::Encrypted => "Messages, files and calls are encrypted on each device. The person who runs the server cannot read them.",
            Self::Open => "The person who runs the server can read all messages and files and can listen to calls. The connection to the server is still encrypted in transit.",
        }
    }
}

/// The one bit per Relay permission that the role editor offers.
pub const RELAY_ROLE_EDITOR: [Permissions; 12] = [
    Permissions::VIEW_CHANNEL,
    Permissions::SEND_MESSAGES,
    Permissions::CONNECT,
    Permissions::STREAM,
    Permissions::MANAGE_CHANNELS,
    Permissions::MANAGE_MESSAGES,
    Permissions::KICK_MEMBERS,
    Permissions::BAN_MEMBERS,
    Permissions::MODERATE_MEMBERS,
    Permissions::CREATE_INSTANT_INVITE,
    Permissions::MANAGE_ROLES,
    Permissions::ADMINISTRATOR,
];

/// A channel rule in Relay can only allow or deny these. It lists all that is allowed there, so the buttons
/// have two states and no "inherit".
pub const RELAY_CHANNEL_EDITOR: [Permissions; 4] =
    [Permissions::VIEW_CHANNEL, Permissions::SEND_MESSAGES, Permissions::CONNECT, Permissions::STREAM];
pub const RELAY_CHANNEL_RULE_NOTE: &str =
    "In Relay, this channel's rule replaces the usual permissions here: anything not allowed is denied.";

/// Relay's built-in Moderator and Administrator roles cannot be edited or removed.
pub fn relay_is_builtin_role(position: i64, is_everyone: bool) -> bool {
    !is_everyone && matches!(position, 1001 | 1002)
}

/// Copies an invitation made here. The page only knows its handle; the link never enters the page.
pub async fn relay_copy_invite(handle: &str) -> bool {
    !handle.is_empty() && relay::invoke::<Value>("guild_admin.copyInvite", &json!({"handle": handle})).await.is_ok()
}

const RELAY_INVITATION: &str = "https://thebengine.github.io/Relay/#";

/// What a click on a Relay invitation in a message does: open the join screen.
pub fn relay_invitation_action(url: &str) -> Option<Callback> {
    let link = Str::from(url.to_owned());
    (url.starts_with(RELAY_INVITATION) && relay::is_connected()).then(|| {
        Callback::new(move |()| {
            let link = link.clone();
            view::spawn(async move {
                if relay::invoke::<Value>("guild_admin.openInvitation", &json!({"link": link})).await.is_err() {
                    slots::TOAST.call(Toast { kind: "error", text: "This invitation link is not complete.".into() });
                }
            });
        })
    })
}

/// What one invitation allows, below the link to copy.
pub fn relay_invite_terms(guild: Id, uses: u32, seconds: u32) -> Str {
    if relay_kind(guild) == Some(RelayKind::Encrypted) {
        return "It works once, for one person, for 24 hours, and lets their Relay check that the invitation came from you.".into();
    }
    let who = if uses == 1 { "once, for one person".to_string() } else { format!("for {uses} people") };
    format!("It works {who}, for {}.", duration(seconds)).into()
}

/// Only an open community's invitations can work more than once or longer.
pub fn relay_invite_limits_choosable(guild: Id) -> bool {
    guilds().get_guild(guild).is_some_and(|guild| guild.has_feature("RELAY_OPEN"))
}

fn duration(seconds: u32) -> String {
    let plural = |n: u32, unit: &str| format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    match seconds {
        86_400 => "24 hours".to_string(),
        s if s % 86_400 == 0 => plural(s / 86_400, "day"),
        s if s % 3_600 == 0 => plural(s / 3_600, "hour"),
        s => plural(((f64::from(s) / 60.0).round() as u32).max(1), "minute"),
    }
}

/// Leaving a Relay community only removes it from this PC.
pub mod relay_leave {
    use super::*;

    pub const MENU: &str = "Remove from this PC";
    pub fn title(name: &str) -> Str {
        if name.is_empty() { "Remove this community from this PC?".into() } else { tr!("Remove {name} from this PC?", name) }
    }
    pub const BODY: &str = "This signs you out here and removes the saved connection. You stay a member: the people who run the community still see you in its member list. Your account, messages and encryption keys are kept, and you can add the community again later with an invitation.";
    pub const TOAST: &str = "Removed from this PC";
    pub const FAILED_TITLE: &str = "Could not remove the community";
    pub const FAILED_BODY: &str = "If this is the only community you are signed in to here, use Log out in your account menu instead. Otherwise try again in a moment.";
}

/// Webhooks, in open communities only. The secret address stays in the core, which copies it.
pub mod relay_webhook {
    use super::*;

    pub const ADDRESS_LABEL: &str = "Webhook address";
    pub const ADDRESS_NOTE: &str = "The address contains a secret, so Relay only keeps it on this PC until you close Relay. Copy it into the service that should post here. If it is lost, make a new secret: you get a new address and the old one stops working.";
    pub const COPY: &str = "Copy address";
    pub const RENEW: &str = "New secret";
    pub const RENEW_CONFIRM: &str = "Make new secret";
    pub const RENEW_WARNING: &str = "Anything that uses the old address stops posting here until you give it the new one.";

    async fn ask(webhook: Id) -> Result<Value, RelayError> {
        relay::invoke("guild_admin.copyWebhook", &json!({"webhook_id": webhook})).await
    }

    /// The text to show as a toast, good or bad.
    pub async fn copy(webhook: Id) -> Result<Str, Str> {
        match ask(webhook).await {
            Ok(_) => Ok("Webhook address copied".into()),
            Err(error) if error.message.is_empty() => Err("Relay could not copy the address.".into()),
            Err(error) => Err(error.message),
        }
    }

    /// The same for a new secret.
    pub async fn renew(webhook: Id) -> Result<Str, Str> {
        if http::post(format!("/webhooks/{webhook}/relay-secret")).done().await.is_err() {
            return Err("Relay could not make a new secret. Try again in a moment.".into());
        }
        Ok(match ask(webhook).await {
            Ok(_) => "New address copied. The old one no longer works.".into(),
            Err(_) => "New secret made. Use Copy address to copy it.".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_long_an_invitation_works() {
        assert_eq!(duration(86_400), "24 hours");
        assert_eq!(duration(172_800), "2 days");
        assert_eq!(duration(3_600), "1 hour");
        assert_eq!(duration(1_800), "30 minutes");
        assert_eq!(duration(10), "1 minute");
    }
}
