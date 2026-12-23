// SPDX-License-Identifier: AGPL-3.0-or-later

/// Which devices a permission was just given for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaDevices {
    Audio,
    Video,
}

crate::slots! {
    /// The lists of microphones, speakers and cameras are to be read again (`refreshMediaDeviceLists`).
    pub REFRESH_MEDIA_DEVICES(MediaDevices);
}
