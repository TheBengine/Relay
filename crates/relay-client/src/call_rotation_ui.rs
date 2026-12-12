//! Hands a key change to the running call's audio and video.
//!
//! The network worker decides when a running call may take new keys in place
//! (network_call_rotation.rs). Here they reach the audio engine and the video
//! connection, which keep their devices, transport and shared sources open.
use super::*;

/// Shown while the call sends and plays nothing because someone left.
pub(super) const HOLD_NOTICE: &str =
    "Someone left the call. Sound and video pause while Relay prepares new keys, then continue by themselves.";

impl RelayApp {
    pub(super) fn rotate_call_media(
        &mut self,
        channel_id: String,
        keys: std::sync::Arc<crate::e2ee::CallKeys>,
        immediate: bool,
    ) {
        let audio = self
            .media
            .as_ref()
            .is_some_and(|media| media.rotate_call_keys(keys.clone(), immediate));
        #[cfg(feature = "native-rtc")]
        let video = self
            .rtc
            .as_ref()
            .is_none_or(|rtc| rtc.rotate_keys(keys, immediate));
        #[cfg(not(feature = "native-rtc"))]
        let video = true;
        if !audio || !video {
            // Nothing running could take the keys (the audio stopped, or the
            // video connection is busy or gone). One restart, the way every
            // key change worked before, brings the call back on the new keys.
            self.send(Command::RestartCallMedia { channel_id });
            return;
        }
        if self.voice_encryption_error.as_deref() == Some(HOLD_NOTICE) {
            self.voice_encryption_error = None;
        }
        self.request_video_connection();
    }

    pub(super) fn hold_call_media(&mut self, channel_id: String) {
        let audio = self
            .media
            .as_ref()
            .is_some_and(crate::media::MediaEngine::hold_call_keys);
        #[cfg(feature = "native-rtc")]
        let video = self.rtc.as_ref().is_none_or(crate::rtc::RtcSession::hold_keys);
        #[cfg(not(feature = "native-rtc"))]
        let video = true;
        if !audio || !video {
            // The hold could not be delivered: stop the media instead of
            // letting it run on keys someone who left still has.
            self.send(Command::RestartCallMedia { channel_id });
            return;
        }
        self.voice_encryption_error = Some(HOLD_NOTICE.into());
    }
}
