// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/section_registry/VoiceVideoSections.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Section;

#[rustfmt::skip]
pub const ROWS: &[Section] = &[
    Section { id: "audio", tab: "voice_video", label: "Audio", description: Some("Configure your microphone, speakers, input mode, processing, and voice sounds."), keywords: &["Audio", "Voice", "Microphone", "Mic", "Input", "Audio input", "Input device", "Device", "Speaker", "Output", "Audio output", "Output device", "Headphones", "Volume", "Input volume", "Output volume", "Loudness", "Audio level", "Screen share audio", "Screen share audio boost", "Audio boost", "Boost", "Push-to-talk", "PTT", "Release delay", "Voice activation", "Activity threshold", "Auto sensitivity", "Keybind", "Shortcut", "Noise", "Suppression", "Noise suppression", "DeepFilter", "DeepFilterNet", "Echo", "Echo cancellation", "Background noise", "Cancellation", "Input profile", "Focused voice", "Direct input", "Custom profile", "Mic test", "Microphone test", "Entrance sound", "Voice entrance sound"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "video", tab: "voice_video", label: "Video", description: Some("Configure your camera, screen sharing quality, previews, and frame rate."), keywords: &["Camera", "Webcam", "Video", "Video input", "Camera device", "Video preview", "Camera preview", "Camera test", "Camera effects", "Background effects", "Camera quality", "Resolution", "Screen sharing quality", "Screen share quality", "Screen sharing", "Screen share", "Streaming", "Frame rate", "FPS", "Bitrate", "HD", "1080p", "1440p", "Source quality"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "in-call-behavior", tab: "voice_video", label: "In-call behaviour", description: Some("Choose whether joining a peer-to-peer call asks for confirmation first."), keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
