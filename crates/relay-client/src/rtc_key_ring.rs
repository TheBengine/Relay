//! Changing a running video connection's keys in place.
//!
//! A connection opened this way keeps one key per member and epoch in the
//! frame cryptor's key ring. Every frame names the ring slot it was encrypted
//! with, so during a join frames under the old and the new epoch are both
//! read, and after a leave the old epoch's slots are overwritten at once.
//! `call_key_schedule` decides which epoch is sent and accepted when; this
//! file applies those decisions to the ring. A connection opened the earlier
//! way (one slot, slot 0) never comes through here.
use super::*;
use crate::call_key_schedule::{
    video_slot, Change, KeySchedule, EMPTY_VIDEO_SLOT, VIDEO_KEY_SLOTS,
};

/// How many wrong-key frames of one member are dropped before that member's
/// video is reported as failed and the connection stops. A wrong-key frame is
/// never shown either way. After a leave, members who have not received the
/// new keys yet still send under the old ones for a moment; with the earlier
/// limit of 0 their first such frame would end everyone's video. Counted per
/// member since that member's last key, across camera, screen and its sound.
const WRONG_KEY_FRAMES_TOLERATED: i32 = 3000;

/// Shared between the interface and the video worker.
#[derive(Clone, Default)]
pub(super) struct KeyChangeShared {
    pub(super) in_place: bool,
    /// Set by the interface at once: nothing received is shown or played.
    pub(super) held: Arc<AtomicBool>,
    /// The newest confirmed keys. They decide whose publications are accepted.
    pub(super) current: Arc<Mutex<Option<Arc<CallKeys>>>>,
}

/// The members the connection currently accepts media from.
pub(super) fn member_keys(state: &WorkerState) -> Arc<CallKeys> {
    state
        .key_change
        .current
        .lock()
        .ok()
        .and_then(|current| current.clone())
        .unwrap_or_else(|| state.call_keys.clone())
}

pub(super) struct VideoKeyRing {
    provider: KeyProvider,
    schedule: KeySchedule,
    local: String,
    group_id: String,
    /// Members whose key the slot of each installed epoch holds.
    installed: HashMap<u64, Vec<String>>,
}

pub(super) fn in_place_room_options(keys: &CallKeys) -> Result<(RoomOptions, VideoKeyRing), String> {
    crate::media::validate_call_keys(keys)?;
    let provider = KeyProvider::new(KeyProviderOptions {
        // Epoch keys are installed explicitly; nothing is ever ratcheted.
        ratchet_window_size: 0,
        failure_tolerance: WRONG_KEY_FRAMES_TOLERATED,
        key_ring_size: VIDEO_KEY_SLOTS,
        ..Default::default()
    });
    let mut ring = VideoKeyRing {
        provider: provider.clone(),
        schedule: KeySchedule::new(keys.epoch),
        local: keys.local_user_id.clone(),
        group_id: keys.group_id.clone(),
        installed: HashMap::new(),
    };
    ring.install(keys)?;
    // Senders created from here on start on this epoch's slot.
    provider.set_sender_key_index(video_slot(keys.epoch));
    let mut options = RoomOptions::default();
    options.auto_subscribe = false;
    options.encryption = Some(E2eeOptions {
        encryption_type: EncryptionType::Gcm,
        key_provider: provider,
    });
    Ok((options, ring))
}

impl VideoKeyRing {
    pub(super) fn held(&self) -> bool {
        self.schedule.held()
    }
    pub(super) fn next_deadline(&self) -> Option<Instant> {
        self.schedule.next_deadline()
    }
    /// Keys of another call or account are never installed.
    pub(super) fn belongs(&self, keys: &CallKeys) -> bool {
        keys.local_user_id == self.local
            && keys.group_id == self.group_id
            && crate::media::validate_call_keys(keys).is_ok()
    }
    /// New confirmed keys. Returns true when sending moved to another slot.
    pub(super) fn rotate(
        &mut self,
        room: &Room,
        keys: &CallKeys,
        immediate: bool,
        now: Instant,
    ) -> Result<bool, String> {
        let changes = self.schedule.rotate(keys.epoch, immediate, now);
        self.apply(room, changes, Some(keys))
    }
    pub(super) fn hold(&mut self, room: &Room) -> Result<(), String> {
        let changes = self.schedule.hold();
        self.apply(room, changes, None).map(|_| ())
    }
    /// Returns true when sending moved to another slot.
    pub(super) fn poll(&mut self, room: &Room, now: Instant) -> Result<bool, String> {
        let changes = self.schedule.poll(now);
        self.apply(room, changes, None)
    }
    fn apply(
        &mut self,
        room: &Room,
        changes: Vec<Change>,
        incoming: Option<&CallKeys>,
    ) -> Result<bool, String> {
        let mut moved = false;
        for change in changes {
            match change {
                Change::Accept(epoch) => {
                    let keys = incoming
                        .filter(|keys| keys.epoch == epoch)
                        .ok_or("Protected video keys are missing for a key change")?;
                    self.install(keys)?;
                }
                Change::SendWith(epoch) => {
                    self.send_with(room, video_slot(epoch));
                    moved = true;
                }
                Change::StopSending => self.send_with(room, EMPTY_VIDEO_SLOT),
                Change::Forget(epoch) => self.forget(epoch)?,
            }
        }
        Ok(moved)
    }
    fn install(&mut self, keys: &CallKeys) -> Result<(), String> {
        let slot = video_slot(keys.epoch);
        // An epoch far enough back to share this slot loses it without the
        // overwrite that would destroy the key installed now.
        self.installed
            .retain(|epoch, _| *epoch == keys.epoch || video_slot(*epoch) != slot);
        for (user, sender) in &keys.sender_keys {
            if !self
                .provider
                .set_key(&user.clone().into(), slot, sender.rtc.to_vec())
            {
                return Err("Install protected RTC participant key failed".into());
            }
        }
        self.installed
            .insert(keys.epoch, keys.sender_keys.keys().cloned().collect());
        Ok(())
    }
    /// The frame cryptor has no way to remove a key, so a forgotten epoch's
    /// slot is overwritten with random bytes for every member that had one.
    fn forget(&mut self, epoch: u64) -> Result<(), String> {
        let Some(users) = self.installed.remove(&epoch) else {
            return Ok(());
        };
        let slot = video_slot(epoch);
        for user in users {
            let mut unusable = zeroize::Zeroizing::new([0_u8; 32]);
            getrandom::getrandom(&mut *unusable)
                .map_err(|_| "Secure randomness is unavailable for a protected video key change")?;
            if !self.provider.set_key(&user.into(), slot, unusable.to_vec()) {
                return Err("Retire protected RTC participant key failed".into());
            }
        }
        Ok(())
    }
    fn send_with(&self, room: &Room, slot: i32) {
        // New senders first, so a track published right now cannot start on
        // the previous slot; then every sender that already exists.
        self.provider.set_sender_key_index(slot);
        for ((identity, _), cryptor) in room.e2ee_manager().frame_cryptors() {
            if identity.to_string() == self.local {
                cryptor.set_key_index(slot);
            }
        }
    }
}

/// After a key change: stop receiving from anyone the new keys leave out, and
/// start receiving from members whose publications arrived before the keys
/// that include them. Returns the receivers to remove.
pub(super) fn resync_remote_publications(
    room: &Room,
    keys: &CallKeys,
    video_visible: bool,
    remote_video: &mut HashMap<String, RemoteTrackPublication>,
    remote_audio: &mut HashMap<String, RemoteTrackPublication>,
) -> Vec<(String, livekit::id::TrackSid)> {
    let mut dropped = Vec::new();
    for participant in room.remote_participants().values() {
        let user = participant.identity().to_string();
        for publication in participant.track_publications().values() {
            let video = publication.kind() == TrackKind::Video;
            let kind = if publication.source() == TrackSource::Camera {
                "camera"
            } else if publication.source() == TrackSource::ScreenshareAudio {
                "application-audio"
            } else {
                "screen"
            };
            let key = format!("{user}:{kind}");
            let known = if video { &mut *remote_video } else { &mut *remote_audio };
            let tracked = known
                .get(&key)
                .is_some_and(|current| current.sid() == publication.sid());
            if !verified_publication(keys, &user, publication) {
                if tracked {
                    known.remove(&key);
                    publication.set_subscribed(false);
                    dropped.push((key, publication.sid()));
                }
            } else if !known.contains_key(&key) {
                publication.set_subscribed(!video || video_visible);
                known.insert(key, publication.clone());
            }
        }
    }
    dropped
}
