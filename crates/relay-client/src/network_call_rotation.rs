//! Keeps a running call's media going when the call's keys change.
//!
//! Before this, every join or leave made each app leave the voice room, join
//! it again and restart audio, camera and screen sharing. Here the worker
//! decides, per key change, whether the running media can take the new keys in
//! place (`Update::VoiceKeysRotated`), must stop both directions until new keys
//! exist (`Update::VoiceKeysHeld`), or has to fall back to the old restart
//! because a member's app cannot change keys in place.
//!
//! The rule that keeps the encryption as strong as the restart was: old keys
//! may only stay in use while everyone who holds them is still in the call.
//! As soon as a member of the running keys has left, is no longer trusted, or
//! cannot be accounted for, the call is held.
use super::*;

/// What this app announces to the other members when it joins a call.
pub(super) fn call_features() -> Vec<String> {
    vec![relay_protocol::VOICE_FEATURE_KEY_ROTATION.into()]
}

/// The call whose media runs on keys this worker announced to the interface.
pub(super) struct LiveCall {
    channel_id: String,
    group_id: String,
    epoch: u64,
    /// (user, device) of every member of the running keys.
    members: Vec<(String, String)>,
    /// How the current video connection was told to handle key changes.
    /// `None` until a video ticket was issued for this media session.
    video_in_place: Option<bool>,
    held: bool,
}

#[derive(Default)]
pub(super) struct CallRotation {
    live: Option<LiveCall>,
    /// (user, device) of members of this device's voice room whose app
    /// announced in-place key changes, from the latest bootstrap.
    capable: HashSet<(String, String)>,
    /// (user, device) of every member of this device's voice room.
    present: HashSet<(String, String)>,
}

fn members_of(keys: &crate::e2ee::CallKeys) -> Vec<(String, String)> {
    keys.sender_keys
        .iter()
        .map(|(user, sender)| (user.clone(), sender.device_id.clone()))
        .collect()
}

/// True when someone who holds the running keys is not in the new keys.
pub(super) fn member_left(running: &[(String, String)], next: &crate::e2ee::CallKeys) -> bool {
    running.iter().any(|(user, device)| {
        next.sender_keys
            .get(user)
            .is_none_or(|sender| &sender.device_id != device)
    })
}

impl CallRotation {
    fn all_capable(&self, keys: &crate::e2ee::CallKeys) -> bool {
        // The own entry counts too: it shows the server relays the feature.
        members_of(keys)
            .iter()
            .all(|member| self.capable.contains(member))
    }
    fn everyone_present_is_capable(&self) -> bool {
        self.present.iter().all(|m| self.capable.contains(m))
    }
}

impl Worker {
    fn live_call(&self, channel: &str) -> Option<&LiveCall> {
        let c = self.connection.as_ref()?;
        c.call_rotation.live.as_ref().filter(|live| {
            live.channel_id == channel
                && c.voice_channel.as_deref() == Some(channel)
                && c.crypto_call_epoch == Some(live.epoch)
        })
    }
    /// True while the running call's media may stay up across a key change:
    /// no member's app needs the restart and the video connection, if any,
    /// was opened for in-place changes.
    pub(super) fn call_changes_in_place(&self, channel: &str) -> bool {
        self.live_call(channel)
            .is_some_and(|live| live.video_in_place != Some(false))
            && self
                .connection
                .as_ref()
                .is_some_and(|c| c.call_rotation.everyone_present_is_capable())
    }
    /// Voice was started or restarted on these keys.
    pub(super) fn call_media_started(&mut self, channel: &str, keys: &crate::e2ee::CallKeys) {
        if let Some(c) = &mut self.connection {
            c.call_rotation.live = Some(LiveCall {
                channel_id: channel.into(),
                group_id: keys.group_id.clone(),
                epoch: keys.epoch,
                members: members_of(keys),
                video_in_place: None,
                held: false,
            });
        }
    }
    /// The keys are looked after on their own clock, so they can hold somebody
    /// who came after Relay last looked at who is in the room. Whether that
    /// person's app takes new keys in a running call is not known then, and
    /// the call would stop for nothing. Look again before deciding.
    pub(super) fn know_everyone_with_keys(&mut self, keys: &crate::e2ee::CallKeys) {
        let Some(c) = &self.connection else {
            return;
        };
        if members_of(keys).iter().all(|member| c.call_rotation.present.contains(member)) {
            return;
        }
        let (server_id, user_id) = (c.server_id.clone(), c.session.user.id.clone());
        if let Ok(bootstrap) = self.get::<Bootstrap>("/api/bootstrap") {
            if validate_bootstrap_identity(&server_id, &user_id, &bootstrap).is_ok() {
                self.note_call_members(&bootstrap);
            }
        }
    }
    /// A video ticket goes out with these keys. Returns how that connection
    /// must handle key changes, and remembers the answer for the call.
    pub(super) fn video_changes_in_place(
        &mut self,
        channel: &str,
        keys: &crate::e2ee::CallKeys,
    ) -> bool {
        self.know_everyone_with_keys(keys);
        let live = self.live_call(channel).is_some();
        let Some(c) = &mut self.connection else {
            return false;
        };
        let in_place = live
            && c.call_rotation.all_capable(keys)
            && c.call_rotation.everyone_present_is_capable();
        if let Some(call) = c.call_rotation.live.as_mut().filter(|_| live) {
            call.video_in_place = Some(in_place);
        }
        in_place
    }
    /// Every accepted bootstrap: who is in this device's voice room, and whose
    /// app can change keys in place.
    pub(super) fn note_call_members(&mut self, bootstrap: &Bootstrap) {
        let Some(c) = &mut self.connection else {
            return;
        };
        let Some(channel) = c.voice_channel.clone() else {
            c.call_rotation = CallRotation::default();
            return;
        };
        let mut present = HashSet::new();
        let mut capable = HashSet::new();
        for member in bootstrap
            .voice_members
            .iter()
            .filter(|m| m.channel_id == channel)
        {
            let Some(device) = member.device_id.clone() else {
                // A member without a device cannot be matched to call keys.
                present.insert((member.user.id.clone(), String::new()));
                continue;
            };
            let entry = (member.user.id.clone(), device);
            if member
                .features
                .iter()
                .any(|f| f == relay_protocol::VOICE_FEATURE_KEY_ROTATION)
            {
                capable.insert(entry.clone());
            }
            present.insert(entry);
        }
        c.call_rotation.present = present;
        c.call_rotation.capable = capable;
        // An app that needs the restart entered a call that runs in place.
        // Stop the in-place media now, before that app has keys and video: it
        // could not read video sent the in-place way and would end its video
        // with an error. The restart follows when the new keys arrive.
        let mixed = !c.call_rotation.everyone_present_is_capable();
        if mixed
            && self
                .live_call(&channel)
                .is_some_and(|live| live.video_in_place == Some(true))
        {
            let c = self.connection.as_mut().unwrap();
            c.call_rotation.live = None;
            c.crypto_call_epoch = None;
            self.emit(Update::VoiceEncryptionPaused {
                channel_id: channel,
                reconnecting: false,
                error: "Someone joined with an older Relay. Restarting the call's protected media."
                    .into(),
            });
        }
    }
    /// Stops both directions of the running call until new keys are confirmed.
    /// Returns false when the call does not run in place; the caller then
    /// uses the restart.
    pub(super) fn hold_call(&mut self, channel: &str) -> bool {
        if !self.call_changes_in_place(channel) {
            return false;
        }
        let c = self.connection.as_mut().unwrap();
        let live = c.call_rotation.live.as_mut().unwrap();
        if !live.held {
            live.held = true;
            self.emit(Update::VoiceKeysHeld {
                channel_id: channel.into(),
            });
        }
        true
    }
    /// After a group-key commit was applied: hold the call if it removed
    /// anyone who holds the running keys.
    pub(super) fn hold_call_if_member_left(&mut self, target: &Target, scope: &str) {
        let Target::Channel(channel) = target else {
            return;
        };
        let Some(live) = self.live_call(channel) else {
            return;
        };
        let running = live.members.clone();
        let group: Result<_, String> = (|| {
            Ok(self
                .crypto()?
                .device
                .member_identities_for_update(scope)?)
        })();
        let gone = match group {
            Ok(group) => running.iter().any(|(user, device)| {
                !group
                    .iter()
                    .any(|m| &m.user_id == user && &m.device_id == device)
            }),
            Err(_) => true,
        };
        if gone {
            self.hold_call(channel);
        }
    }
    /// Fresh keys exist for the running call. True when the media took them in
    /// place (or already runs on them); false when the caller must restart.
    pub(super) fn rotate_call_in_place(
        &mut self,
        channel: &str,
        keys: &Arc<crate::e2ee::CallKeys>,
    ) -> bool {
        if self.live_call(channel).is_some_and(|live| live.epoch != keys.epoch) {
            self.know_everyone_with_keys(keys);
        }
        if !self.call_changes_in_place(channel) {
            return false;
        }
        let c = self.connection.as_mut().unwrap();
        if !c.call_rotation.all_capable(keys) {
            return false;
        }
        let live = c.call_rotation.live.as_mut().unwrap();
        if live.group_id != keys.group_id || keys.epoch < live.epoch {
            return false;
        }
        if keys.epoch == live.epoch && !live.held {
            return true;
        }
        // A held call, or keys without someone who had the old ones: the old
        // keys are dropped at once. Otherwise someone only joined.
        let immediate = live.held || member_left(&live.members, keys);
        live.epoch = keys.epoch;
        live.members = members_of(keys);
        live.held = false;
        c.crypto_call_epoch = Some(keys.epoch);
        self.emit(Update::VoiceKeysRotated {
            channel_id: channel.into(),
            keys: keys.clone(),
            immediate,
        });
        true
    }
    /// The running call's keys could not be confirmed this round. True when
    /// the media stays up (held if anyone who holds the running keys may be
    /// gone); false when the caller must pause it the old way.
    pub(super) fn call_keys_unconfirmed(&mut self, channel: &str) -> bool {
        if !self.call_changes_in_place(channel) {
            return false;
        }
        let c = self.connection.as_ref().unwrap();
        let running = c.call_rotation.live.as_ref().unwrap().members.clone();
        let in_room = running
            .iter()
            .all(|member| c.call_rotation.present.contains(member));
        // Without end-to-end encryption the server makes the keys; a failed
        // request leaves nothing to compare, so the call is held.
        let open = c.chat.is_open();
        let group = self
            .crypto_scope(&Target::Channel(channel.into()))
            .and_then(|scope| Ok(self.crypto()?.device.members(&scope)?));
        let unchanged = in_room
            && !open
            && group.is_ok_and(|group| {
                running.iter().all(|(user, device)| {
                    group
                        .iter()
                        .any(|m| &m.user_id == user && &m.device_id == device)
                })
            });
        if !unchanged {
            self.hold_call(channel);
        }
        true
    }
    /// The interface lost the running media (for example its audio stopped)
    /// and cannot take keys in place: fall back to one restart.
    pub(super) fn restart_call_media(&mut self, channel: &str) {
        if let Some(c) = &mut self.connection {
            if c.voice_channel.as_deref() == Some(channel) {
                c.call_rotation.live = None;
                c.crypto_call_epoch = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(members: &[(&str, &str)]) -> crate::e2ee::CallKeys {
        crate::e2ee::CallKeys {
            group_id: "group".into(),
            scope: "scope".into(),
            epoch: 1,
            local_user_id: members[0].0.into(),
            local_device_id: members[0].1.into(),
            sender_keys: members
                .iter()
                .map(|(user, device)| {
                    (
                        (*user).to_owned(),
                        crate::e2ee::SenderKeys {
                            device_id: (*device).into(),
                            opus: zeroize::Zeroizing::new([1; 32]),
                            rtc: zeroize::Zeroizing::new([2; 32]),
                        },
                    )
                })
                .collect(),
            voice_replay: Default::default(),
        }
    }
    fn pair(user: &str, device: &str) -> (String, String) {
        (user.into(), device.into())
    }

    #[test]
    fn only_a_missing_or_replaced_holder_of_the_running_keys_counts_as_a_leave() {
        let running = vec![pair("a", "a1"), pair("b", "b1")];
        // Someone joined: everyone who had the keys is still there.
        assert!(!member_left(&running, &keys(&[("a", "a1"), ("b", "b1"), ("c", "c1")])));
        assert!(!member_left(&running, &keys(&[("a", "a1"), ("b", "b1")])));
        // Someone left, or came back on another device.
        assert!(member_left(&running, &keys(&[("a", "a1")])));
        assert!(member_left(&running, &keys(&[("a", "a1"), ("b", "b2")])));
        assert!(member_left(&running, &keys(&[("a", "a1"), ("c", "c1")])));
    }

    #[test]
    fn in_place_changes_need_every_member_to_announce_them() {
        let mut state = CallRotation::default();
        state.present = [pair("a", "a1"), pair("b", "b1")].into();
        state.capable = [pair("a", "a1")].into();
        assert!(!state.everyone_present_is_capable());
        assert!(!state.all_capable(&keys(&[("a", "a1"), ("b", "b1")])));
        assert!(state.all_capable(&keys(&[("a", "a1")])));
        state.capable.insert(pair("b", "b1"));
        assert!(state.everyone_present_is_capable());
        assert!(state.all_capable(&keys(&[("a", "a1"), ("b", "b1")])));
        // The same account on a device that announced nothing does not count.
        assert!(!state.all_capable(&keys(&[("a", "a1"), ("b", "b2")])));
        // An empty room list (an older server relays no features) allows nothing.
        let empty = CallRotation::default();
        assert!(!empty.all_capable(&keys(&[("a", "a1")])));
    }
}
