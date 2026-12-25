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
    /// "Move messaging to the new UI": `clips.*`, `files.*`, `messaging.*`.
    Messaging,
    /// "Move friends and DMs to new UI": `people.*` (group invitations).
    People,
}

/// Namespaces other streams own. Their methods are listed in their own
/// documents; the dispatcher accepts any name under these prefixes.
pub const OTHER_NAMESPACES: &[(&str, Owner)] = &[
    ("call.", Owner::Voice),
    ("devices.", Owner::Voice),
    ("clips.", Owner::Messaging),
    ("files.", Owner::Messaging),
    ("messaging.", Owner::Messaging),
    ("people.", Owner::People),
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
    ("connection.route", "The way to the server on screen changed (connection.route.watch)"),
    ("flow", "The current step of an open multi-step flow"),
    ("panel", "New content for an open panel"),
    ("screens", "Relay asks the page to open a screen (a relay:// link opens the join flow); read it with screens.take"),
];

/// The methods of the Relay-only stream. Grouped as in the inventory.
pub const METHODS: &[Method] = &[
    // Voice and video settings (R13-R36). Edits change a draft that Listen to
    // Myself plays live; `save` applies the draft to calls, as in the egui UI.
    read("audio.catalog", "R17 R19 R20 R22 R24", "Choices with labels and descriptions: noise models (also the comparison models of Compare voice models), strengths, voice chain presets and stage sliders, receive latency, packet lengths, loss recovery, automatic volume models"),
    read("audio.settings.get", "R13-R30", "Saved and draft voice settings, whether the draft differs, and the delay estimate for the draft"),
    write("audio.settings.patch", "R13-R30", "Merge a change into the draft; answers like get"),
    write("audio.settings.save", "R13-R30", "Apply the draft to calls and save it"),
    write("audio.quick.patch", "R13-R30", "Change saved voice settings at once, as the menus of a call do; an open draft keeps its other edits; answers like get"),
    read("audio.level", "R13", "The microphone's level in the call now (RMS after the input volume, 0 while muted or outside a call)"),
    write("audio.settings.discard", "R13-R30", "Drop the draft"),
    write("audio.settings.reset", "R33", "Reset voice and video settings to a new profile's defaults (into the draft)"),
    write("audio.chain.preset", "R22", "Apply a voice chain preset to the draft"),
    read("audio.ptt_key.get", "R14", "The push-to-talk key, which works while Relay is in the background"),
    write("audio.ptt_key.set", "R14", "Change the push-to-talk key (the page sends the key's KeyboardEvent.code)"),
    action("audio.listen.start", "R30", "Start Listen to Myself with the draft"),
    action("audio.listen.stop", "R30", "Stop Listen to Myself"),
    read("audio.live", "R15 R22 R30", "What the voice settings page shows moving: the microphone's level, the level that opens it, what each voice chain stage turns down, and whether Listen to Myself runs"),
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
    action("sounds.play", "R36", "Play Relay's sound for a Fluxer sound that is due (patch 007); a looping ring repeats until sounds.stop"),
    action("sounds.stop", "R36", "Stop a looping sound (the incoming ring), or all with no name"),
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
    action("screens.take", "R40", "The next screen Relay asked to open ({kind, params} of a flow), or null"),
    action("flow.open", "R39 R40 R41 R44 R54 R56", "Start a multi-step Relay flow (join, invite, host setup, handover, Relay account, password reset); answers with its first step"),
    write("flow.input", "R39 R41 R44 R54 R56", "Type into or choose in a field of the current step"),
    action("flow.action", "R39 R41 R44 R54 R56", "Press a button of the current step"),
    action("flow.close", "R39 R41 R44 R54 R56", "Close the flow (cancels what can be cancelled)"),
    read("connection.get", "R37", "How to connect for new invitations, and allow http sign-in"),
    write("connection.patch", "R37", "Change the connection method"),
    action("connection.route.watch", "R37", "Which way Relay reaches the server of the community on screen (guild_id null: the Friends service); later changes come on topic connection.route"),
    read("communities.list", "R38", "Saved communities with their connection and sign-in state"),
    read("communities.problems", "R38", "Saved servers that are away or need a sign-in, for the notice above the page"),
    action("communities.sign_out", "R38", "Sign out of one community"),
    action("communities.remove", "R38", "Forget a saved community on this PC"),
    // Tabs whose content depends on many states (hosting, hosts, account,
    // updates, help ...) are described by Rust as panels and drawn by one
    // component with Fluxer's controls, like the flows above. See PANELS.
    read("panel.get", "R42 R43 R45 R46 R47 R48 R49 R50 R52 R54-R66", "The current content of a Relay panel (see PANELS)"),
    write("panel.input", "R42 R43 R45 R46 R47 R48 R49 R50 R52 R54-R66", "Change a field of a panel"),
    action("panel.action", "R42 R43 R45 R46 R47 R48 R49 R50 R52 R54-R66", "Press a button of a panel"),
    action("access.check", "R51", "What a person can do in a channel, and why"),
];

/// Panels: settings content Rust describes (sections of text, fields and
/// buttons) for the page to draw. `(id, where it is shown, inventory rows)`.
pub const PANELS: &[(&str, &str, &str)] = &[
    ("hosting", "Server settings > Hosting", "R42 R46"),
    ("hosts", "Server settings > Hosts (move to another host opens the handover flow)", "R43 R44 R45"),
    ("invites", "Server settings > Invites, guest join switch", "R39"),
    ("backups", "Server settings > Backups", "R47"),
    ("discord", "Server settings > Discord sharing", "R48"),
    ("uploads", "Server settings > File limits", "R49"),
    ("chat_features", "Server settings > Chat features", "R50"),
    ("storage", "User settings > Storage", "R52"),
    ("account", "User settings > My Account, section Relay account and community login", "R54 R55 R56 R57 R58"),
    ("this_pc", "User settings > Privacy & safety, section This PC", "R59 R60"),
    ("updates", "User settings > Updates", "R61"),
    ("help", "User settings > Help", "R62"),
    ("desktop", "User settings > Advanced, sections Desktop, About Relay, Reset", "R63 R64 R65 R66"),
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
    fn panel_ids_are_unique_and_name_rows() {
        let ids: HashSet<_> = PANELS.iter().map(|(id, _, _)| *id).collect();
        assert_eq!(ids.len(), PANELS.len());
        assert!(PANELS.iter().all(|(_, _, rows)| rows.starts_with('R')));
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
        assert_eq!(owner("people.groupInvitations"), Some(Owner::People));
        assert_eq!(owner("audio.unknown"), None);
    }

    #[test]
    fn risky_actions_ask_to_confirm_it_is_you() {
        for name in ["e2ee.device.reset", "e2ee.devices.revoke", "protection.set"] {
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
