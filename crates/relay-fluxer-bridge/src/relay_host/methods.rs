// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every method and event topic of the Relay-only channel, in one list.
//!
//! The list is the contract with the TypeScript side
//! (`ui/fluxer/relay/host/methods.ts` mirrors it, and a test checks that the
//! two agree). The dispatcher refuses to register a handler for a name that
//! is not here, so a method cannot exist without being written down.

/// Which work stream answers a namespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// "Build new UI for Relay-only features": everything in [`METHODS`].
    RelayOnly,
    /// "Move voice and screen share to new UI": `call.*`, `devices.*`.
    Voice,
    /// "Move messaging to the new UI": `clips.*`, `files.*`.
    Messaging,
}

/// Namespaces other streams own. Their methods are listed in their own
/// documents; the dispatcher accepts any name under these prefixes.
pub const OTHER_NAMESPACES: &[(&str, Owner)] = &[
    ("call.", Owner::Voice),
    ("devices.", Owner::Voice),
    ("clips.", Owner::Messaging),
    ("files.", Owner::Messaging),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodKind {
    /// Reads state; never changes anything.
    Read,
    /// Changes a saved setting.
    Write,
    /// Starts something (a backup, a transfer, a server).
    Action,
}

#[derive(Clone, Copy, Debug)]
pub struct Method {
    pub name: &'static str,
    pub kind: MethodKind,
    /// The server may answer `confirmation_required` ("confirm it's you").
    pub confirm: bool,
    /// The inventory row(s) in `docs/fluxer-ui/relay-only-features.md`.
    pub rows: &'static str,
    pub summary: &'static str,
}

const fn read(name: &'static str, rows: &'static str, summary: &'static str) -> Method {
    Method { name, kind: MethodKind::Read, confirm: false, rows, summary }
}
const fn write(name: &'static str, rows: &'static str, summary: &'static str) -> Method {
    Method { name, kind: MethodKind::Write, confirm: false, rows, summary }
}
const fn action(name: &'static str, rows: &'static str, summary: &'static str) -> Method {
    Method { name, kind: MethodKind::Action, confirm: false, rows, summary }
}
const fn confirmed(mut method: Method) -> Method {
    method.confirm = true;
    method
}

/// Topics the core pushes events on. The page subscribes by topic.
pub const TOPICS: &[(&str, &str)] = &[
    ("audio", "Saved and draft voice settings changed, delay estimate, live meters while a settings page or call is open"),
    ("audio.diagnostics", "Live call diagnostics while the Troubleshooting tab is open"),
    ("e2ee", "Encryption readiness, people, devices and security-code changes"),
    ("e2ee.backup", "History backup progress"),
    ("e2ee.transfer", "History transfer progress, and an approval request on the old PC"),
    ("connection", "Connection method and the saved communities list"),
    ("invite", "Route checks for an invitation being joined"),
    ("hosting", "This PC's server: setup progress, status, sharing checks"),
    ("hosts", "Hosts page state for a community, handover and copy progress"),
    ("backup", "Community backup and restore progress"),
    ("account", "Relay account and community link state"),
    ("update", "Update status and download progress"),
    ("flow", "The current step of an open multi-step flow"),
    ("help", "Service health"),
    ("storage", "Data location move status"),
];

/// The methods of the Relay-only stream. Grouped as in the inventory.
pub const METHODS: &[Method] = &[
    // Voice and video settings (R13-R36). Edits change a draft that Listen to
    // Myself plays live; `save` applies the draft to calls, as in the egui UI.
    read("audio.catalog", "R17 R19 R20 R22 R24", "Choices with labels and descriptions: noise models (also the comparison models of Compare voice models), strengths, voice chain presets and stage sliders, receive latency, packet lengths, loss recovery, automatic volume models"),
    read("audio.settings.get", "R13-R30", "Saved and draft voice settings, whether the draft differs, and the delay estimate for the draft"),
    write("audio.settings.patch", "R13-R30", "Merge a change into the draft; answers like get"),
    write("audio.settings.save", "R13-R30", "Apply the draft to calls and save it"),
    write("audio.settings.discard", "R13-R30", "Drop the draft"),
    write("audio.settings.reset", "R33", "Reset voice and video settings to a new profile's defaults (into the draft)"),
    write("audio.chain.preset", "R22", "Apply a voice chain preset to the draft"),
    read("audio.ptt_key.get", "R14", "The push-to-talk key, which works while Relay is in the background"),
    write("audio.ptt_key.set", "R14", "Change the push-to-talk key (the page sends the key's KeyboardEvent.code)"),
    action("audio.listen.start", "R30", "Start Listen to Myself with the draft"),
    action("audio.listen.stop", "R30", "Stop Listen to Myself"),
    read("audio.setup.get", "R31", "Whether guided sound setup was offered"),
    write("audio.setup.done", "R31", "Remember that guided sound setup was finished or skipped"),
    action("audio.diagnostics.watch", "R33", "Turn live diagnostics events on or off"),
    read("video.settings.get", "R32", "Camera, camera quality, screen-share defaults and encoders"),
    write("video.settings.patch", "R32", "Change video settings"),
    read("squads.list", "R35", "Squads saved on this PC for the selected community, with members"),
    write("squads.create", "R35", "Create a squad"),
    write("squads.rename", "R35", "Rename a squad"),
    write("squads.delete", "R35", "Delete a squad"),
    write("squads.add", "R35", "Add a person to a squad"),
    write("squads.remove", "R35", "Remove a person from a squad"),
    action("communities.switch", "R38", "Open another saved community"),
    read("lan.profile.get", "R34", "The LAN voice preset"),
    write("lan.profile.set", "R34", "Turn the LAN voice preset on or off"),
    read("sounds.get", "R36", "Event sounds, the local sound library and volume"),
    write("sounds.patch", "R36", "Choose sounds, volume and join sounds"),
    action("sounds.import", "R36", "Add a WAV file to the local sound library"),
    action("sounds.preview", "R36", "Play one event sound"),
    // Encryption (R1-R11).
    read("e2ee.status", "R1 R2 R6", "Readiness for the selected community and the open-mode choice"),
    read("e2ee.people", "R3", "People with their verification state and pending security-code changes"),
    read("e2ee.verify.get", "R3", "The security code to compare with one person"),
    write("e2ee.verify.confirm", "R3", "Mark one person as verified after comparing codes"),
    write("e2ee.trust.accept", "R2", "Accept a changed security code"),
    write("e2ee.verify.remove", "R3", "Remove the verified mark from one device (the key stays trusted)"),
    action("e2ee.notice.dismiss", "R2", "Dismiss a notice about a changed code or a new own device"),
    read("e2ee.devices", "R4", "Your registered encryption devices"),
    confirmed(action("e2ee.devices.revoke", "R4", "Revoke another of your devices (the page sends the typed device id)")),
    confirmed(action("e2ee.device.reset", "R5", "Make a new device on this PC")),
    write("e2ee.open_mode.accept", "R6", "Accept this server's open (not end-to-end encrypted) mode on this PC"),
    action("e2ee.retry", "R1", "Check encryption again"),
    read("e2ee.backup.status", "R7", "Whether a history backup exists and when it was made"),
    action("e2ee.backup.create", "R7", "Create a history backup with its own passphrase"),
    action("e2ee.backup.open", "R7", "Open a history backup with its passphrase"),
    read("e2ee.backup.messages", "R7", "A page of messages from the opened backup"),
    action("e2ee.backup.close", "R7", "Close the opened backup"),
    read("e2ee.transfer.get", "R8", "Whether history can be moved here, and a transfer in progress"),
    action("e2ee.transfer.start", "R8", "Ask for history on this new PC; answers with a transfer code"),
    action("e2ee.transfer.receive", "R8", "Receive the history after the original PC approved the code"),
    action("e2ee.transfer.approve", "R8", "Approve a transfer on the old PC with the code"),
    action("e2ee.transfer.cancel", "R8", "Cancel a transfer"),
    read("protection.get", "R9", "A community's message protection mode and who has agreed"),
    confirmed(write("protection.set", "R9", "Turn end-to-end encryption off or on for a community")),
    // Connections and joining (R37-R40).
    action("flow.open", "R39 R40 R41 R44 R54 R56", "Start a multi-step Relay flow (join, invite, host setup, handover, Relay account, password reset); answers with its first step"),
    write("flow.input", "R39 R41 R44 R54 R56", "Type into or choose in a field of the current step"),
    action("flow.action", "R39 R41 R44 R54 R56", "Press a button of the current step"),
    action("flow.close", "R39 R41 R44 R54 R56", "Close the flow (cancels what can be cancelled)"),
    read("connection.get", "R37", "How to connect for new invitations, and allow http sign-in"),
    write("connection.patch", "R37", "Change the connection method"),
    read("communities.list", "R38", "Saved communities with their connection and sign-in state"),
    write("communities.set_route", "R38", "Change one community's connection method"),
    action("communities.sign_out", "R38", "Sign out of one community"),
    action("communities.remove", "R38", "Forget a saved community on this PC"),
    action("invite.inspect", "R39 R40", "Read an invitation: community name and the routes it offers"),
    action("invite.check", "R39", "Check the routes of an invitation from this PC"),
    action("invite.join", "R39", "Join with the chosen route"),
    action("invite.firewall.allow", "R39", "Ask Windows to allow Relay's account-free connection"),
    action("invite.lan_code", "R39", "Join a server on this network with its local code"),
    // Hosting (R41-R53).
    read("hosting.status", "R41 R42", "This PC's server: running, reachable, sharing mode"),
    action("hosting.check", "R41", "Network, router and firewall checks before sharing"),
    action("hosting.create", "R41", "Create a server on this PC"),
    action("hosting.start", "R42", "Start this PC's server"),
    action("hosting.stop", "R42", "Stop this PC's server"),
    action("hosting.sharing.set", "R41", "Change how friends reach this PC's server"),
    read("hosts.get", "R43", "Co-hosts, their accepted roles and takeover protection"),
    write("hosts.set_role", "R43", "Offer or remove a host role for a member"),
    write("hosts.accept_role", "R43", "Accept or decline a role offered to you"),
    confirmed(action("hosts.takeover.enable", "R43", "Turn on takeover protection")),
    read("handover.get", "R44", "State of a move to another host"),
    confirmed(action("handover.start", "R44", "Start moving this community to another host")),
    action("handover.cancel", "R44", "Stop a move"),
    read("replica.get", "R45", "The copy of this community on this PC"),
    write("replica.set", "R45", "Keep or stop keeping a copy on this PC"),
    read("lan.discovery.get", "R46", "Whether people on this network can find this PC's server"),
    write("lan.discovery.set", "R46", "Turn local network discovery on or off"),
    read("backup.list", "R47", "Community backups on the server"),
    action("backup.create", "R47", "Create a backup on the server"),
    action("backup.save_local", "R47", "Save a backup to this PC"),
    confirmed(action("backup.restore", "R47", "Restore a backup (replaces the community)")),
    read("discord.get", "R48", "Discord /relay sharing state"),
    write("discord.set", "R48", "Turn Discord sharing on or off and set its label"),
    read("uploads.get", "R49", "File allowances for the community and its roles"),
    write("uploads.set", "R49", "Change file allowances"),
    read("chat_features.get", "R50", "Host link previews and fast search"),
    write("chat_features.set", "R50", "Turn host link previews and fast search on or off"),
    action("access.check", "R51", "What a person can do in a channel, and why"),
    read("storage.get", "R52", "Where Relay keeps its data on this PC"),
    action("storage.move", "R52", "Move Relay's data at the next start"),
    // Account and safety (R54-R60).
    read("account.relay.get", "R54", "Relay account state"),
    action("account.relay.sign_in", "R54", "Sign in to the Relay account in the browser"),
    action("account.relay.sign_out", "R54", "Sign out of the Relay account"),
    write("account.relay.stay_signed_in", "R54", "Remember the Relay account on this PC"),
    read("account.link.get", "R55", "Whether this community login is linked to the Relay account"),
    action("account.link.start", "R55", "Link this community login"),
    action("account.link.remove", "R55", "Remove the link"),
    confirmed(action("account.recovery_code.create", "R56", "Create a community password recovery code")),
    action("account.password.reset_with_code", "R56", "Set a new community password with a reset or recovery code"),
    confirmed(action("account.export", "R58", "Download my data, plus readable protected messages from this PC")),
    action("account.passkey.create", "R57", "Create a passkey with Windows Hello"),
    read("privacy.get", "R59 R60", "Remember login, remember drafts, game activity"),
    write("privacy.patch", "R59 R60", "Change those"),
    action("privacy.clear_drafts", "R59", "Clear saved drafts on this PC"),
    action("privacy.clear_outbox", "R59", "Clear saved outgoing messages on this PC"),
    // App, help and updates (R61-R66).
    read("update.get", "R61", "Version, update status and automatic checks"),
    action("update.check", "R61", "Check for an update now"),
    action("update.download", "R61", "Download and verify an update"),
    action("update.install", "R61", "Install and reopen Relay"),
    write("update.settings.patch", "R61", "Turn automatic checks on or off"),
    read("help.health", "R62", "Live status per service"),
    read("help.recovery", "R62", "Recovery help topics"),
    action("help.report.preview", "R62", "Build a support report to read before sharing"),
    action("help.report.save", "R62", "Save the support report as a file"),
    read("app.desktop.get", "R63", "Start with Windows, keep running in the background"),
    write("app.desktop.patch", "R63", "Change those"),
    read("app.about", "R64", "Version, build details, licences"),
    action("app.reset_appearance", "R65", "Reset appearance settings"),
    read("app.link_previews.get", "R66", "Show link previews from communities"),
    write("app.link_previews.set", "R66", "Change that"),
];

/// The catalogue entry for a name, if the Relay-only stream owns it.
pub fn find(name: &str) -> Option<&'static Method> {
    METHODS.iter().find(|method| method.name == name)
}

/// Who answers a method name, or `None` if nobody does.
pub fn owner(name: &str) -> Option<Owner> {
    if find(name).is_some() {
        return Some(Owner::RelayOnly);
    }
    OTHER_NAMESPACES
        .iter()
        .find(|(prefix, _)| name.starts_with(prefix))
        .map(|(_, owner)| *owner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay_host::envelope::valid_method_name;
    use std::collections::HashSet;

    #[test]
    fn names_are_valid_unique_and_not_in_another_streams_namespace() {
        let mut seen = HashSet::new();
        for method in METHODS {
            assert!(valid_method_name(method.name), "{}", method.name);
            assert!(seen.insert(method.name), "duplicate {}", method.name);
            assert!(
                OTHER_NAMESPACES.iter().all(|(prefix, _)| !method.name.starts_with(prefix)),
                "{} is in another stream's namespace",
                method.name
            );
            assert!(!method.summary.is_empty() && method.rows.starts_with('R'), "{}", method.name);
        }
    }

    #[test]
    fn topics_are_unique() {
        let names: HashSet<_> = TOPICS.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.len(), TOPICS.len());
    }

    #[test]
    fn owners_follow_the_agreed_split() {
        assert_eq!(owner("audio.settings.get"), Some(Owner::RelayOnly));
        assert_eq!(owner("call.join"), Some(Owner::Voice));
        assert_eq!(owner("devices.list"), Some(Owner::Voice));
        assert_eq!(owner("clips.record"), Some(Owner::Messaging));
        assert_eq!(owner("audio.unknown"), None);
    }

    #[test]
    fn risky_actions_ask_to_confirm_it_is_you() {
        for name in ["e2ee.device.reset", "backup.restore", "protection.set", "account.export"] {
            assert!(find(name).unwrap().confirm, "{name}");
        }
        assert!(METHODS.iter().filter(|m| m.kind == MethodKind::Read).all(|m| !m.confirm));
    }

    /// `ui/fluxer/relay/host/methods.ts` lists exactly these methods and
    /// topics, in the same order, so the page cannot call a name Rust lacks.
    #[test]
    fn typescript_mirror_lists_the_same_methods() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/fluxer/relay/host/methods.ts");
        let text = std::fs::read_to_string(path).expect("methods.ts");
        let quoted = |section: &str| -> Vec<String> {
            let start = text.find(section).expect(section);
            let body = &text[start..];
            let body = &body[..body.find("] as const").unwrap()];
            body.lines()
                .filter_map(|line| line.trim().strip_prefix('\'')?.strip_suffix("',").map(str::to_owned))
                .collect()
        };
        let methods: Vec<String> = METHODS.iter().map(|m| m.name.to_owned()).collect();
        assert_eq!(quoted("RELAY_METHODS = ["), methods);
        let topics: Vec<String> = TOPICS.iter().map(|(t, _)| (*t).to_owned()).collect();
        assert_eq!(quoted("RELAY_TOPICS = ["), topics);
    }

    /// Every inventory row that names a method namespace has at least one
    /// method, so a row cannot be forgotten. Rows answered entirely by other
    /// streams or with no new screen are listed here explicitly.
    #[test]
    fn every_inventory_row_is_covered() {
        let elsewhere = ["R10", "R11", "R12", "R53", "R67", "R68"];
        let mut covered: HashSet<u32> = HashSet::new();
        for method in METHODS {
            for part in method.rows.split_whitespace() {
                let part = part.trim_start_matches('R');
                if let Some((a, b)) = part.split_once("-R") {
                    let (a, b): (u32, u32) = (a.parse().unwrap(), b.parse().unwrap());
                    covered.extend(a..=b);
                } else {
                    covered.insert(part.parse().unwrap());
                }
            }
        }
        for row in 1..=68u32 {
            let id = format!("R{row}");
            assert!(
                covered.contains(&row) || elsewhere.contains(&id.as_str()),
                "inventory row {id} has no method"
            );
        }
    }
}
