//! Voice messages and join sounds: recording, Opus encoding and playback.
//!
//! Recording and playback each open their own short-lived audio stream on a
//! worker thread, so they never touch the call's audio engine. A voice message
//! is an ordinary attachment: in a protected community it is encrypted on this
//! PC before upload like any other file.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use relay_protocol::voice_clip::{self, VoiceClip, FRAME_SAMPLES, SAMPLE_RATE};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Voice messages shorter than this are treated as an accidental click.
pub(crate) const MIN_MESSAGE_MS: u32 = 500;
const BITRATE: i32 = 24_000;

pub(crate) fn file_name() -> String {
    format!(
        "Voice message {}.{}",
        chrono::Local::now().format("%Y-%m-%d %H.%M.%S"),
        voice_clip::EXTENSION
    )
}

/// True for an attachment that should be shown as a voice message player.
pub(crate) fn is_voice_attachment(attachment: &relay_protocol::Attachment) -> bool {
    attachment.mime == voice_clip::MIME
        || attachment
            .name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(voice_clip::EXTENSION))
}

/// Encodes 48 kHz mono samples. The last frame is padded with silence.
pub(crate) fn encode(samples: &[f32]) -> Result<VoiceClip, String> {
    if samples.is_empty() {
        return Err("Nothing was recorded.".into());
    }
    let mut encoder =
        opus::Encoder::new(SAMPLE_RATE, opus::Channels::Mono, opus::Application::Voip)
            .map_err(|e| format!("The voice encoder could not start: {e}"))?;
    encoder
        .set_bitrate(opus::Bitrate::Bits(BITRATE))
        .map_err(|e| format!("The voice encoder could not start: {e}"))?;
    let mut packets = Vec::with_capacity(samples.len() / FRAME_SAMPLES + 1);
    let mut frame = vec![0.0f32; FRAME_SAMPLES];
    let mut out = vec![0u8; voice_clip::MAX_PACKET_BYTES];
    for chunk in samples.chunks(FRAME_SAMPLES) {
        frame.fill(0.0);
        for (slot, sample) in frame.iter_mut().zip(chunk) {
            *slot = if sample.is_finite() {
                sample.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        let length = encoder
            .encode_float(&frame, &mut out)
            .map_err(|e| format!("The recording could not be encoded: {e}"))?;
        packets.push(out[..length].to_vec());
    }
    if packets.len() > voice_clip::MAX_FRAMES {
        return Err("Voice messages can be up to five minutes long.".into());
    }
    Ok(VoiceClip {
        waveform: voice_clip::waveform(samples, voice_clip::WAVEFORM_BARS),
        packets,
    })
}

/// Decodes a clip to 48 kHz mono samples.
pub(crate) fn decode(clip: &VoiceClip) -> Result<Vec<f32>, String> {
    let mut decoder = opus::Decoder::new(SAMPLE_RATE, opus::Channels::Mono)
        .map_err(|e| format!("The voice decoder could not start: {e}"))?;
    let mut samples = Vec::with_capacity(clip.packets.len() * FRAME_SAMPLES);
    // An Opus packet holds at most 120 ms.
    let mut buffer = vec![0.0f32; FRAME_SAMPLES * 6];
    for packet in &clip.packets {
        let decoded = decoder
            .decode_float(packet, &mut buffer, false)
            .map_err(|_| "This voice message is damaged.".to_string())?;
        samples.extend_from_slice(&buffer[..decoded]);
    }
    Ok(samples)
}

/// Linear resampling; good enough for speech and short sounds.
pub(crate) fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() || from == 0 || to == 0 {
        return input.to_vec();
    }
    let length = (input.len() as u64 * to as u64 / from as u64) as usize;
    let step = from as f64 / to as f64;
    (0..length)
        .map(|i| {
            let position = i as f64 * step;
            let index = position as usize;
            let fraction = (position - index as f64) as f32;
            let a = input[index.min(input.len() - 1)];
            let b = input[(index + 1).min(input.len() - 1)];
            a + (b - a) * fraction
        })
        .collect()
}

/// Reads a PCM or float WAV file (any rate, mono or stereo) as 48 kHz mono.
pub(crate) fn wav_samples(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let bad = || "Choose a WAV file with PCM or float audio.".to_string();
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(bad());
    }
    let mut at = 12;
    let mut format: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = &bytes[at + 8..bytes.len().min(at + 8 + size)];
        if id == b"fmt " && body.len() >= 16 {
            format = Some((
                u16::from_le_bytes([body[0], body[1]]),
                u16::from_le_bytes([body[2], body[3]]),
                u32::from_le_bytes(body[4..8].try_into().unwrap()),
                u16::from_le_bytes([body[14], body[15]]),
            ));
        } else if id == b"data" {
            data = Some(body);
        }
        at = at
            .saturating_add(8)
            .saturating_add(size)
            .saturating_add(size & 1);
    }
    let ((encoding, channels, rate, bits), data) = (format.ok_or_else(bad)?, data.ok_or_else(bad)?);
    if channels == 0 || channels > 8 || !(8_000..=192_000).contains(&rate) {
        return Err(bad());
    }
    let frame_bytes = channels as usize * bits as usize / 8;
    if frame_bytes == 0 {
        return Err(bad());
    }
    let sample = |chunk: &[u8]| -> Option<f32> {
        match (encoding, bits) {
            (1, 16) => Some(i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0),
            (1, 24) => Some(
                ((i32::from_le_bytes([0, chunk[0], chunk[1], chunk[2]])) >> 8) as f32 / 8_388_608.0,
            ),
            (1, 8) => Some((chunk[0] as f32 - 128.0) / 128.0),
            (3, 32) => Some(f32::from_le_bytes(chunk[..4].try_into().ok()?)),
            (0xfffe, 16) => Some(i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0),
            _ => None,
        }
    };
    let width = bits as usize / 8;
    let mut mono = Vec::with_capacity(data.len() / frame_bytes);
    for frame in data.chunks_exact(frame_bytes) {
        let mut sum = 0.0;
        for channel in frame.chunks_exact(width) {
            sum += sample(channel).ok_or_else(bad)?;
        }
        mono.push(sum / channels as f32);
    }
    Ok(resample(&mono, rate, SAMPLE_RATE))
}

/// Builds a join sound from a WAV file: at most three seconds, quiet ends faded.
pub(crate) fn join_sound_from_wav(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut samples = wav_samples(bytes)?;
    let limit = (SAMPLE_RATE * voice_clip::MAX_JOIN_SOUND_MS / 1000) as usize;
    samples.truncate(limit);
    let fade = 480.min(samples.len() / 2);
    let length = samples.len();
    for i in 0..fade {
        let gain = i as f32 / fade as f32;
        samples[i] *= gain;
        samples[length - 1 - i] *= gain;
    }
    let bytes = encode(&samples)?.encode().map_err(str::to_string)?;
    VoiceClip::validate_join_sound(&bytes).map_err(str::to_string)?;
    Ok(bytes)
}

fn find_device(input: bool, selected: &Option<String>) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if let Some(name) = selected {
        let devices = if input {
            host.input_devices()
        } else {
            host.output_devices()
        }
        .map_err(|e| format!("List audio devices: {e}"))?;
        for device in devices {
            if device.name().ok().as_ref() == Some(name) {
                return Ok(device);
            }
        }
    }
    if input {
        host.default_input_device()
    } else {
        host.default_output_device()
    }
    .ok_or_else(|| {
        if input {
            "No microphone found.".to_string()
        } else {
            "No playback device found.".to_string()
        }
    })
}

/// A recording in progress. Dropping it stops the microphone.
pub(crate) struct Recorder {
    stop: Arc<AtomicBool>,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: Arc<AtomicU32>,
    error: Arc<Mutex<Option<String>>>,
    worker: Option<std::thread::JoinHandle<()>>,
    started: Instant,
}

fn capture<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    samples: Arc<Mutex<Vec<f32>>>,
    limit: usize,
    error: Arc<Mutex<Option<String>>>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    let channels = config.channels.max(1) as usize;
    device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            if let Ok(mut samples) = samples.lock() {
                for frame in data.chunks(channels) {
                    if samples.len() >= limit {
                        break;
                    }
                    let sum: f32 = frame
                        .iter()
                        .map(|s| cpal::Sample::to_sample::<f32>(*s))
                        .sum();
                    samples.push(sum / frame.len() as f32);
                }
            }
        },
        move |e| {
            if let Ok(mut error) = error.lock() {
                *error = Some(format!("Microphone stopped: {e}"));
            }
        },
        None,
    )
}

impl Recorder {
    pub(crate) fn start(input_device: Option<String>) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let samples = Arc::new(Mutex::new(Vec::new()));
        let rate = Arc::new(AtomicU32::new(0));
        let error = Arc::new(Mutex::new(None));
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);
        let worker = {
            let (stop, samples, rate, error) =
                (stop.clone(), samples.clone(), rate.clone(), error.clone());
            std::thread::Builder::new()
                .name("relay-voice-message".into())
                .spawn(move || {
                    let opened = (|| -> Result<cpal::Stream, String> {
                        let device = find_device(true, &input_device)?;
                        let supported = device
                            .default_input_config()
                            .map_err(|e| format!("Microphone format: {e}"))?;
                        let config: cpal::StreamConfig = supported.config();
                        rate.store(config.sample_rate.0, Ordering::SeqCst);
                        let limit = (config.sample_rate.0 as u64
                            * voice_clip::MAX_MESSAGE_MS as u64
                            / 1000) as usize;
                        let stream = match supported.sample_format() {
                            cpal::SampleFormat::F32 => {
                                capture::<f32>(&device, &config, samples, limit, error)
                            }
                            cpal::SampleFormat::I16 => {
                                capture::<i16>(&device, &config, samples, limit, error)
                            }
                            cpal::SampleFormat::U16 => {
                                capture::<u16>(&device, &config, samples, limit, error)
                            }
                            cpal::SampleFormat::I32 => {
                                capture::<i32>(&device, &config, samples, limit, error)
                            }
                            other => {
                                return Err(format!("Unsupported microphone format {other:?}"))
                            }
                        }
                        .map_err(|e| format!("The microphone could not start: {e}"))?;
                        stream
                            .play()
                            .map_err(|e| format!("The microphone could not start: {e}"))?;
                        Ok(stream)
                    })();
                    match opened {
                        Ok(stream) => {
                            let _ = ready_tx.send(Ok(()));
                            while !stop.load(Ordering::SeqCst) {
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            drop(stream);
                        }
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                        }
                    }
                })
                .map_err(|e| format!("Recording could not start: {e}"))?
        };
        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                let _ = worker.join();
                return Err(e);
            }
            Err(_) => {
                stop.store(true, Ordering::SeqCst);
                return Err("The microphone did not answer.".into());
            }
        }
        Ok(Self {
            stop,
            samples,
            rate,
            error,
            worker: Some(worker),
            started: Instant::now(),
        })
    }

    pub(crate) fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// True when five minutes are used up.
    pub(crate) fn full(&self) -> bool {
        self.elapsed() >= Duration::from_millis(voice_clip::MAX_MESSAGE_MS as u64)
    }

    pub(crate) fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|e| e.clone())
    }

    /// Recent loudness, 0.0 to 1.0, for a level meter.
    pub(crate) fn level(&self) -> f32 {
        let Ok(samples) = self.samples.lock() else {
            return 0.0;
        };
        let tail = &samples[samples.len().saturating_sub(2048)..];
        if tail.is_empty() {
            return 0.0;
        }
        ((tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32).sqrt() * 4.0).min(1.0)
    }

    fn halt(&mut self) -> Vec<f32> {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.samples
            .lock()
            .map(|mut s| std::mem::take(&mut *s))
            .unwrap_or_default()
    }

    /// Stops and returns the encoded clip, ready to attach.
    pub(crate) fn finish(self) -> Result<Vec<u8>, String> {
        encode(&self.finish_samples()?)?
            .encode()
            .map_err(str::to_string)
    }

    /// Stops and returns the take at `SAMPLE_RATE`, mono, for a window that
    /// lets the user trim it before it is encoded (the new window's voice
    /// message review).
    pub(crate) fn finish_samples(mut self) -> Result<Vec<f32>, String> {
        let samples = self.halt();
        if let Some(error) = self.error() {
            return Err(error);
        }
        let samples = resample(&samples, self.rate.load(Ordering::SeqCst), SAMPLE_RATE);
        if (samples.len() as u64 * 1000 / SAMPLE_RATE as u64) < MIN_MESSAGE_MS as u64 {
            return Err("The recording was too short.".into());
        }
        Ok(samples)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.halt();
    }
}

/// A clip playing on the output device. Dropping it stops playback.
pub(crate) struct Playback {
    stop: Arc<AtomicBool>,
    position: Arc<AtomicUsize>,
    length: usize,
    done: Arc<AtomicBool>,
}

fn render<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    samples: Arc<Vec<f32>>,
    position: Arc<AtomicUsize>,
    volume: f32,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let channels = config.channels.max(1) as usize;
    device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let mut at = position.load(Ordering::Relaxed);
            for frame in data.chunks_mut(channels) {
                let value = samples.get(at).copied().unwrap_or(0.0) * volume;
                for slot in frame {
                    *slot = T::from_sample(value);
                }
                at = at.saturating_add(1);
            }
            position.store(at, Ordering::Relaxed);
        },
        |_| {},
        None,
    )
}

impl Playback {
    pub(crate) fn start(
        samples: &[f32],
        output_device: Option<String>,
        volume: f32,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        let position = Arc::new(AtomicUsize::new(0));
        let source = samples.to_vec();
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<usize, String>>(1);
        {
            let (stop, done, position) = (stop.clone(), done.clone(), position.clone());
            let volume = if volume.is_finite() {
                volume.clamp(0.0, 2.0)
            } else {
                1.0
            };
            std::thread::Builder::new()
                .name("relay-voice-playback".into())
                .spawn(move || {
                    let opened = (|| -> Result<(cpal::Stream, usize), String> {
                        let device = find_device(false, &output_device)?;
                        let supported = device
                            .default_output_config()
                            .map_err(|e| format!("Playback format: {e}"))?;
                        let config: cpal::StreamConfig = supported.config();
                        let samples =
                            Arc::new(resample(&source, SAMPLE_RATE, config.sample_rate.0));
                        let length = samples.len();
                        let stream = match supported.sample_format() {
                            cpal::SampleFormat::F32 => {
                                render::<f32>(&device, &config, samples, position.clone(), volume)
                            }
                            cpal::SampleFormat::I16 => {
                                render::<i16>(&device, &config, samples, position.clone(), volume)
                            }
                            cpal::SampleFormat::U16 => {
                                render::<u16>(&device, &config, samples, position.clone(), volume)
                            }
                            cpal::SampleFormat::I32 => {
                                render::<i32>(&device, &config, samples, position.clone(), volume)
                            }
                            other => return Err(format!("Unsupported playback format {other:?}")),
                        }
                        .map_err(|e| format!("Playback could not start: {e}"))?;
                        stream
                            .play()
                            .map_err(|e| format!("Playback could not start: {e}"))?;
                        Ok((stream, length))
                    })();
                    match opened {
                        Ok((stream, length)) => {
                            let _ = ready_tx.send(Ok(length));
                            while !stop.load(Ordering::SeqCst)
                                && position.load(Ordering::Relaxed) < length
                            {
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            // Let the device drain its last buffer.
                            std::thread::sleep(Duration::from_millis(60));
                            drop(stream);
                        }
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                        }
                    }
                    done.store(true, Ordering::SeqCst);
                })
                .map_err(|e| format!("Playback could not start: {e}"))?;
        }
        let length = ready_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "The playback device did not answer.".to_string())??;
        Ok(Self {
            stop,
            position,
            length,
            done,
        })
    }

    pub(crate) fn finished(&self) -> bool {
        self.done.load(Ordering::SeqCst)
    }

    /// 0.0 to 1.0
    pub(crate) fn progress(&self) -> f32 {
        if self.length == 0 {
            return 1.0;
        }
        (self.position.load(Ordering::Relaxed) as f32 / self.length as f32).min(1.0)
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: u32) -> Vec<f32> {
        (0..(SAMPLE_RATE * ms / 1000))
            .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / SAMPLE_RATE as f32).sin() * 0.3)
            .collect()
    }

    #[test]
    fn speech_survives_encoding_and_decoding() {
        let samples = tone(1000);
        let clip = encode(&samples).unwrap();
        assert_eq!(clip.duration_ms(), 1000);
        assert_eq!(clip.waveform.len(), voice_clip::WAVEFORM_BARS);
        let bytes = clip.encode().unwrap();
        // Roughly 24 kbit/s.
        assert!(bytes.len() < 4_500, "{}", bytes.len());
        let decoded = decode(&VoiceClip::decode(&bytes).unwrap()).unwrap();
        assert_eq!(decoded.len(), samples.len());
        let energy: f32 =
            decoded[4800..].iter().map(|s| s * s).sum::<f32>() / (decoded.len() - 4800) as f32;
        assert!(energy > 0.01, "{energy}");
    }

    #[test]
    fn wav_files_become_short_join_sounds() {
        let mut wav = Vec::new();
        let pcm: Vec<i16> = (0..44_100 * 5)
            .map(|i| ((i % 100) as i16 - 50) * 200)
            .collect();
        let data: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        wav.extend(b"RIFF");
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(44_100u32.to_le_bytes());
        wav.extend((44_100u32 * 2).to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(&data);
        let samples = wav_samples(&wav).unwrap();
        assert_eq!(samples.len(), 48_000 * 5);
        let sound = join_sound_from_wav(&wav).unwrap();
        assert_eq!(
            VoiceClip::validate_join_sound(&sound)
                .unwrap()
                .duration_ms(),
            3_000
        );
        assert!(wav_samples(b"RIFF0000WAVE").is_err());
        assert!(wav_samples(b"not a wav file").is_err());
    }

    #[test]
    fn resampling_keeps_duration() {
        assert_eq!(resample(&vec![0.0; 44_100], 44_100, 48_000).len(), 48_000);
        assert_eq!(resample(&[1.0, 2.0], 48_000, 48_000), vec![1.0, 2.0]);
        assert!(resample(&[], 44_100, 48_000).is_empty());
    }

    #[test]
    fn voice_attachments_are_recognised_by_type_or_name() {
        let mut a = relay_protocol::Attachment {
            name: "x.RVC".into(),
            ..Default::default()
        };
        assert!(is_voice_attachment(&a));
        a.name = "x.ogg".into();
        assert!(!is_voice_attachment(&a));
        a.mime = voice_clip::MIME.into();
        assert!(is_voice_attachment(&a));
        assert!(file_name().ends_with(".rvc"));
    }
}
