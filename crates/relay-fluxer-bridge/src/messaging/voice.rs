//! Relay voice messages for Fluxer's player.
//!
//! A Relay voice message is a `.rvc` clip (`relay_protocol::voice_clip`):
//! Opus packets plus a loudness outline. Fluxer's `VoiceMessagePlayer` plays
//! an attachment URL in an `<audio>` element and draws `waveform` (base64)
//! for `duration` seconds. WebView2 plays Ogg Opus, so the bridge repacks the
//! same Opus packets into an Ogg stream (RFC 7845). Nothing is re-encoded and
//! the clip stays a `.rvc` attachment on the wire, so older Relay clients are
//! unaffected.
use relay_protocol::voice_clip::{VoiceClip, SAMPLE_RATE};

/// Fluxer's `MessageFlags.VOICE_MESSAGE` (`packages/constants/src/ChannelConstants.ts`).
pub const VOICE_MESSAGE_FLAG: u64 = 1 << 13;

const SERIAL: u32 = u32::from_be_bytes(*b"RVC1");
const VENDOR: &[u8] = b"Relay";
/// Most packets per Ogg page: about one second of 20 ms packets.
const PACKETS_PER_PAGE: usize = 50;

/// The clip as an Ogg Opus file. Pre-skip is 0 so playback gives exactly the
/// samples Relay's own player decodes.
pub fn to_ogg_opus(clip: &VoiceClip) -> Vec<u8> {
    let mut out = Vec::new();
    let mut sequence = 0u32;
    let mut head = Vec::with_capacity(19);
    head.extend_from_slice(b"OpusHead");
    head.push(1); // version
    head.push(1); // mono
    head.extend_from_slice(&0u16.to_le_bytes()); // pre-skip
    head.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    head.extend_from_slice(&0i16.to_le_bytes()); // output gain
    head.push(0); // mapping family: mono/stereo
    write_page(&mut out, 0x02, 0, &mut sequence, &[&head]);

    let mut tags = Vec::new();
    tags.extend_from_slice(b"OpusTags");
    tags.extend_from_slice(&(VENDOR.len() as u32).to_le_bytes());
    tags.extend_from_slice(VENDOR);
    tags.extend_from_slice(&0u32.to_le_bytes());
    write_page(&mut out, 0, 0, &mut sequence, &[&tags]);

    let mut granule = 0u64;
    let mut page: Vec<&[u8]> = Vec::new();
    let mut segments = 0usize;
    let count = clip.packets.len();
    for (index, packet) in clip.packets.iter().enumerate() {
        let needed = packet.len() / 255 + 1;
        if !page.is_empty() && (segments + needed > 255 || page.len() == PACKETS_PER_PAGE) {
            write_page(&mut out, 0, granule, &mut sequence, &page);
            page.clear();
            segments = 0;
        }
        page.push(packet);
        segments += needed;
        granule += u64::from(packet_samples(packet).unwrap_or(960));
        if index + 1 == count {
            write_page(&mut out, 0x04, granule, &mut sequence, &page);
        }
    }
    if count == 0 {
        write_page(&mut out, 0x04, 0, &mut sequence, &[]);
    }
    out
}

/// Whole seconds for Fluxer's `duration` (at least 1 for any sound).
pub fn duration_seconds(clip: &VoiceClip) -> u64 {
    let samples: u64 = clip
        .packets
        .iter()
        .map(|packet| u64::from(packet_samples(packet).unwrap_or(960)))
        .sum();
    if samples == 0 {
        0
    } else {
        samples.div_ceil(u64::from(SAMPLE_RATE))
    }
}

/// Fluxer's `waveform`: the loudness bars as base64.
pub fn waveform_base64(clip: &VoiceClip) -> String {
    base64(&clip.waveform)
}

/// Samples at 48 kHz in one Opus packet, from its TOC byte (RFC 6716 3.1).
pub fn packet_samples(packet: &[u8]) -> Option<u32> {
    let toc = *packet.first()?;
    let config = toc >> 3;
    let frame = match config {
        0..=11 => [480, 960, 1920, 2880][usize::from(config % 4)],
        12..=15 => [480, 960][usize::from(config % 2)],
        _ => [120, 240, 480, 960][usize::from(config % 4)],
    };
    let frames = match toc & 0x03 {
        0 => 1,
        1 | 2 => 2,
        _ => u32::from(*packet.get(1)? & 0x3F),
    };
    let samples = frame * frames;
    // RFC 6716: a packet is at most 120 ms.
    (frames > 0 && samples <= 5_760).then_some(samples)
}

fn write_page(out: &mut Vec<u8>, flags: u8, granule: u64, sequence: &mut u32, packets: &[&[u8]]) {
    let start = out.len();
    out.extend_from_slice(b"OggS");
    out.push(0);
    out.push(flags);
    out.extend_from_slice(&granule.to_le_bytes());
    out.extend_from_slice(&SERIAL.to_le_bytes());
    out.extend_from_slice(&sequence.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    let mut lacing = Vec::new();
    for packet in packets {
        lacing.extend(std::iter::repeat_n(255u8, packet.len() / 255));
        lacing.push((packet.len() % 255) as u8);
    }
    debug_assert!(lacing.len() <= 255);
    out.push(lacing.len() as u8);
    out.extend_from_slice(&lacing);
    for packet in packets {
        out.extend_from_slice(packet);
    }
    let crc = ogg_crc(&out[start..]);
    out[start + 22..start + 26].copy_from_slice(&crc.to_le_bytes());
    *sequence += 1;
}

/// CRC-32 with polynomial 0x04C11DB7, no reflection, initial value 0.
fn ogg_crc(bytes: &[u8]) -> u32 {
    let mut crc = 0u32;
    for &byte in bytes {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
    }
    crc
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(ALPHABET[(value >> (18 - 6 * index) & 0x3F) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "voice_tests.rs"]
mod tests;
