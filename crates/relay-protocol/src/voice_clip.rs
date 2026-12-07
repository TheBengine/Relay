//! Relay voice clips: recorded voice messages and per-member join sounds.
//!
//! A clip is Opus audio at 48 kHz mono in 20 ms frames, with a short loudness
//! outline for drawing a waveform before the audio is decoded. The format is
//! Relay's own and deliberately small:
//!
//! ```text
//! "RVC1"                  4 bytes magic
//! frame_count             u16 little endian, 1..=MAX_FRAMES
//! waveform_len            u8, 0..=WAVEFORM_BARS
//! waveform                waveform_len bytes, 0 silent .. 255 loudest
//! frame_count times:
//!   packet_len            u16 little endian, 1..=MAX_PACKET_BYTES
//!   packet                one Opus packet for 20 ms
//! ```
//!
//! A voice message is an ordinary chat attachment, so in a protected community
//! it is encrypted on the sender's PC like any other file. A join sound is a
//! profile asset, readable by the host like an avatar.

/// MIME type of a voice clip attachment.
pub const MIME: &str = "audio/x-relay-voice";
/// File extension used for voice clips.
pub const EXTENSION: &str = "rvc";
pub const MAGIC: &[u8; 4] = b"RVC1";
pub const SAMPLE_RATE: u32 = 48_000;
pub const FRAME_MS: u32 = 20;
pub const FRAME_SAMPLES: usize = 960;
pub const WAVEFORM_BARS: usize = 64;
/// The largest legal Opus packet.
pub const MAX_PACKET_BYTES: usize = 1275;
/// Five minutes.
pub const MAX_FRAMES: usize = 15_000;
/// A voice message is at most five minutes.
pub const MAX_MESSAGE_MS: u32 = 300_000;
/// A join sound is at most three seconds and small enough to fetch on join.
pub const MAX_JOIN_SOUND_MS: u32 = 3_000;
pub const MAX_JOIN_SOUND_BYTES: usize = 48 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceClip {
    pub waveform: Vec<u8>,
    pub packets: Vec<Vec<u8>>,
}

impl VoiceClip {
    pub fn duration_ms(&self) -> u32 {
        self.packets.len() as u32 * FRAME_MS
    }

    pub fn encode(&self) -> Result<Vec<u8>, &'static str> {
        if self.packets.is_empty() || self.packets.len() > MAX_FRAMES {
            return Err("A voice clip needs between 20 ms and five minutes of audio");
        }
        if self.waveform.len() > WAVEFORM_BARS {
            return Err("The waveform outline is too long");
        }
        let mut out = Vec::with_capacity(
            7 + self.waveform.len() + self.packets.iter().map(|p| p.len() + 2).sum::<usize>(),
        );
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(self.packets.len() as u16).to_le_bytes());
        out.push(self.waveform.len() as u8);
        out.extend_from_slice(&self.waveform);
        for packet in &self.packets {
            if packet.is_empty() || packet.len() > MAX_PACKET_BYTES {
                return Err("An audio packet has an invalid size");
            }
            out.extend_from_slice(&(packet.len() as u16).to_le_bytes());
            out.extend_from_slice(packet);
        }
        Ok(out)
    }

    /// Parses a whole clip. Trailing bytes, truncation and empty packets are refused.
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let bad = || "This is not a valid Relay voice clip";
        let rest = bytes.strip_prefix(MAGIC.as_slice()).ok_or_else(bad)?;
        let (count, rest) = take_u16(rest).ok_or_else(bad)?;
        let count = count as usize;
        if count == 0 || count > MAX_FRAMES {
            return Err(bad());
        }
        let (&bars, rest) = rest.split_first().ok_or_else(bad)?;
        let bars = bars as usize;
        if bars > WAVEFORM_BARS || rest.len() < bars {
            return Err(bad());
        }
        let (waveform, mut rest) = rest.split_at(bars);
        let mut packets = Vec::with_capacity(count);
        for _ in 0..count {
            let (len, tail) = take_u16(rest).ok_or_else(bad)?;
            let len = len as usize;
            if len == 0 || len > MAX_PACKET_BYTES || tail.len() < len {
                return Err(bad());
            }
            let (packet, tail) = tail.split_at(len);
            packets.push(packet.to_vec());
            rest = tail;
        }
        if !rest.is_empty() {
            return Err(bad());
        }
        Ok(Self {
            waveform: waveform.to_vec(),
            packets,
        })
    }

    /// Checks a clip uploaded as a join sound.
    pub fn validate_join_sound(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > MAX_JOIN_SOUND_BYTES {
            return Err("A join sound can be up to 48 KB");
        }
        let clip = Self::decode(bytes)?;
        if clip.duration_ms() > MAX_JOIN_SOUND_MS {
            return Err("A join sound can be up to three seconds long");
        }
        Ok(clip)
    }
}

/// True when the bytes start like a voice clip; used to label picked files.
pub fn looks_like_clip(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

fn take_u16(bytes: &[u8]) -> Option<(u16, &[u8])> {
    if bytes.len() < 2 {
        return None;
    }
    let (head, tail) = bytes.split_at(2);
    Some((u16::from_le_bytes([head[0], head[1]]), tail))
}

/// Reduces mono samples to `bars` loudness levels (root mean square, scaled to 0..=255).
pub fn waveform(samples: &[f32], bars: usize) -> Vec<u8> {
    let bars = bars.min(WAVEFORM_BARS);
    if samples.is_empty() || bars == 0 {
        return vec![];
    }
    let bars = bars.min(samples.len());
    let levels: Vec<f32> = (0..bars)
        .map(|bar| {
            let start = bar * samples.len() / bars;
            let end = ((bar + 1) * samples.len() / bars).max(start + 1);
            let chunk = &samples[start..end];
            let power = chunk
                .iter()
                .filter(|s| s.is_finite())
                .map(|s| s * s)
                .sum::<f32>()
                / chunk.len() as f32;
            power.sqrt()
        })
        .collect();
    let peak = levels.iter().copied().fold(0.0f32, f32::max);
    if peak <= f32::EPSILON {
        return vec![0; bars];
    }
    levels
        .into_iter()
        .map(|level| ((level / peak).clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(frames: usize) -> VoiceClip {
        VoiceClip {
            waveform: vec![0, 128, 255],
            packets: (0..frames).map(|i| vec![(i % 251) as u8; 1 + i % 40]).collect(),
        }
    }

    #[test]
    fn clips_round_trip_and_report_their_length() {
        let original = clip(150);
        let bytes = original.encode().unwrap();
        assert!(looks_like_clip(&bytes));
        let decoded = VoiceClip::decode(&bytes).unwrap();
        assert_eq!(decoded, original);
        assert_eq!(decoded.duration_ms(), 3_000);
        assert!(VoiceClip::validate_join_sound(&bytes).is_ok());
    }

    #[test]
    fn damaged_or_padded_clips_are_refused() {
        let bytes = clip(10).encode().unwrap();
        for cut in [0, 3, 4, 6, 7, 9, bytes.len() - 1] {
            assert!(VoiceClip::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut padded = bytes.clone();
        padded.push(0);
        assert!(VoiceClip::decode(&padded).is_err());
        let mut zero_frames = bytes.clone();
        zero_frames[4] = 0;
        zero_frames[5] = 0;
        assert!(VoiceClip::decode(&zero_frames).is_err());
        let mut wrong_magic = bytes;
        wrong_magic[0] = b'X';
        assert!(VoiceClip::decode(&wrong_magic).is_err());
    }

    #[test]
    fn join_sounds_are_short() {
        let long = clip(151).encode().unwrap();
        assert!(VoiceClip::decode(&long).is_ok());
        assert!(VoiceClip::validate_join_sound(&long).is_err());
        let heavy = VoiceClip {
            waveform: vec![],
            packets: vec![vec![1; 400]; 140],
        }
        .encode()
        .unwrap();
        assert!(VoiceClip::validate_join_sound(&heavy).is_err());
    }

    #[test]
    fn encoding_refuses_impossible_clips() {
        assert!(VoiceClip { waveform: vec![], packets: vec![] }.encode().is_err());
        assert!(VoiceClip { waveform: vec![], packets: vec![vec![]] }.encode().is_err());
        assert!(VoiceClip { waveform: vec![0; 65], packets: vec![vec![1]] }.encode().is_err());
        assert!(VoiceClip { waveform: vec![], packets: vec![vec![1; 1276]] }.encode().is_err());
    }

    #[test]
    fn waveform_is_scaled_to_the_loudest_bar() {
        let mut samples = vec![0.0f32; 4800];
        for s in &mut samples[2400..] {
            *s = 0.5;
        }
        let bars = waveform(&samples, 4);
        assert_eq!(bars, vec![0, 0, 255, 255]);
        assert_eq!(waveform(&[], 64), Vec::<u8>::new());
        assert_eq!(waveform(&[0.0; 10], 4), vec![0; 4]);
        assert_eq!(waveform(&[0.1, f32::NAN], 64).len(), 2);
    }
}
