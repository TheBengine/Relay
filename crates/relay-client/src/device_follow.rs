//! Only an explicit System default choice follows Windows. Named devices stay pinned.
use crate::audio_settings::AudioSettings;

/// What Windows reported since the last check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Change {
    pub default_input: bool,
    pub default_output: bool,
    /// A device was added, removed, enabled or disabled.
    pub devices: bool,
}

impl Change {
    pub(crate) fn any(self) -> bool {
        self.default_input || self.default_output || self.devices
    }

    pub(crate) fn merge(&mut self, other: Change) {
        self.default_input |= other.default_input;
        self.default_output |= other.default_output;
        self.devices |= other.devices;
    }
}

/// Windows reports a default change per role and sometimes without a new
/// device; keep only defaults whose name really changed.
pub(crate) fn real_default_changes(
    change: Change,
    before: (&Option<String>, &Option<String>),
    after: (&Option<String>, &Option<String>),
) -> Change {
    Change {
        default_input: change.default_input && before.0 != after.0,
        default_output: change.default_output && before.1 != after.1,
        devices: change.devices,
    }
}

/// Only respond to changes on a side using the system default or to a
/// previously missing device returning. Device errors trigger their own retry.
pub(crate) fn reopen(change: Change, saved: &AudioSettings, missing: bool) -> bool {
    (change.default_input && saved.input_device.is_none())
        || (change.default_output && saved.output_device.is_none())
        || (change.devices && missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_default_side_follows_windows() {
        let mut settings = AudioSettings {
            input_device: Some("USB mic".into()),
            output_device: Some("USB headset".into()),
            ..Default::default()
        };
        let both = Change { default_input: true, default_output: true, devices: true };
        assert!(!reopen(both, &settings, false));
        assert!(reopen(both, &settings, true));
        settings.output_device = None;
        assert!(reopen(both, &settings, false));
        assert!(!reopen(Change { default_input: true, ..Default::default() }, &settings, false));
    }

    #[test]
    fn a_default_notification_without_a_new_default_is_ignored() {
        let speakers = Some("Speakers".to_string());
        let headset = Some("Headset".to_string());
        let mic = Some("Mic".to_string());
        let same = real_default_changes(
            Change { default_output: true, ..Default::default() },
            (&mic, &speakers),
            (&mic, &speakers),
        );
        assert!(!same.any());
        let moved = real_default_changes(
            Change { default_output: true, default_input: true, ..Default::default() },
            (&mic, &speakers),
            (&mic, &headset),
        );
        assert_eq!(moved, Change { default_output: true, ..Default::default() });
    }

}
