// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/utils/SoundUtils.ts

//! Only the names: Relay's core plays the sounds, see [`crate::relay::relay_sounds`].

macro_rules! sounds {
    ($($name:ident $text:literal)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum SoundType { $($name),* }
        impl SoundType {
            pub const ALL: &'static [Self] = &[$(Self::$name),*];
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$name => $text),* }
            }
        }
    };
}
sounds! {
    Deaf "deaf"
    Undeaf "undeaf"
    Mute "mute"
    Unmute "unmute"
    Message "message"
    DirectMessage "direct-message"
    SameChannelMessage "same-channel-message"
    IncomingRing "incoming-ring"
    UserJoin "user-join"
    UserLeave "user-leave"
    UserMove "user-move"
    ViewerJoin "viewer-join"
    ViewerLeave "viewer-leave"
    VoiceDisconnect "voice-disconnect"
    CameraOn "camera-on"
    CameraOff "camera-off"
    ScreenShareStart "screen-share-start"
    ScreenShareStop "screen-share-stop"
}
