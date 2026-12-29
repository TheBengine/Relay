//! Per-source media timing is separate from transport replay and encryption counters.
use crate::adaptive_audio::AdaptiveDelay;
use opus::{Channels, Decoder};
use relay_protocol::{AUDIO_FRAME_SAMPLES, AUDIO_SAMPLE_RATE};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Duration, Instant},
};

#[cfg(test)]
const FRAME: Duration = Duration::from_millis(20);
// Matches the 160 ms AUDIO_FRAME_SAMPLES * 8 cap across 2.5, 5, 10 and 20 ms packets.
const MAX_PACKETS: usize = 64;
pub(crate) mod redundancy;
// A sub-packet worker slip can use the already queued audio. This is a
// catch-up ceiling, not extra jitter or device buffering.
pub(crate) const SHORT_WORKER_STALL: Duration = Duration::from_millis(10);
/// Waiting for late speech may delay a speaker this much. The automatic buffer
/// itself stays at its own, lower ceiling and gives the rest back in pauses.
const MAX_LATE_DELAY_MS: u32 = 120;
// Queue shortening must only remove near-silence. A peak-only 0.01 gate
// also removed quiet words and fricatives. Check both peak and energy.
fn near_silence(samples: &[f32]) -> bool {
    !samples.is_empty()
        && samples.iter().all(|s| s.is_finite() && s.abs() < 0.001)
        && samples.iter().map(|s| s * s).sum::<f32>() / (samples.len() as f32) < 1.0e-8
}

/// Whether an Opus packet carries redundancy for the frame before it (in-band
/// FEC). Only SILK and hybrid packets can. For one frame of up to 20 ms the
/// SILK layer starts with two equiprobable range-coded flags: voice activity,
/// then redundancy (RFC 6716 4.2.3). This decodes exactly those two bits.
fn carries_redundancy(packet: &[u8]) -> bool {
    let Some((&toc, frame)) = packet.split_first() else {
        return false;
    };
    // Configurations 0-15 are SILK or hybrid; code 0 is one frame.
    if toc >> 3 >= 16 || toc & 3 != 0 || frame.is_empty() {
        return false;
    }
    if !opus::packet::get_nb_samples(packet, AUDIO_SAMPLE_RATE).is_ok_and(|n| n <= 960) {
        return false;
    }
    // Range decoder of RFC 6716 4.1 / libopus entdec.c.
    let mut bytes = frame.iter().copied();
    let mut rem = u32::from(bytes.next().unwrap_or(0));
    let mut rng: u32 = 128;
    let mut val: u32 = 127 - (rem >> 1);
    let mut normalize = |rng: &mut u32, val: &mut u32| {
        while *rng <= 1 << 23 {
            *rng <<= 8;
            let previous = rem;
            rem = u32::from(bytes.next().unwrap_or(0));
            let symbol = ((previous << 8) | rem) >> 1;
            *val = ((*val << 8) + (255 & !symbol)) & ((1 << 31) - 1);
        }
    };
    normalize(&mut rng, &mut val);
    let mut bit = |rng: &mut u32, val: &mut u32| {
        let s = *rng >> 1;
        let set = *val < s;
        if !set {
            *val -= s;
        }
        *rng = if set { s } else { *rng - s };
        normalize(rng, val);
        set
    };
    let _voice_activity = bit(&mut rng, &mut val);
    bit(&mut rng, &mut val)
}

/// Queue depth is judged over the last one to two of these windows.
const QUEUE_WINDOW: Duration = Duration::from_millis(500);

/// Lowest number of queued packets seen at playout deadlines. Arrival jitter
/// makes the queue swing; only depth that never went away is standing delay,
/// such as a backlog delivered at once after congestion or a switch to a
/// faster network path.
#[derive(Default)]
struct QueueFloor {
    started: Option<Instant>,
    current: usize,
    previous: Option<usize>,
}

impl QueueFloor {
    fn observe(&mut self, depth: usize, now: Instant) {
        let elapsed = self
            .started
            .map(|started| now.saturating_duration_since(started));
        match elapsed {
            Some(elapsed) if elapsed < QUEUE_WINDOW => self.current = self.current.min(depth),
            _ => {
                self.previous = elapsed
                    .filter(|elapsed| *elapsed < QUEUE_WINDOW * 2)
                    .map(|_| self.current);
                self.current = depth;
                self.started = Some(now);
            }
        }
    }

    fn standing(&self) -> Option<usize> {
        self.previous.map(|previous| previous.min(self.current))
    }

    fn removed_one(&mut self) {
        self.current = self.current.saturating_sub(1);
        self.previous = self.previous.map(|previous| previous.saturating_sub(1));
    }
}

pub(crate) struct Packet {
    timestamp: u64,
    restart: bool,
    bytes: Vec<u8>,
    legacy: bool,
    received: Instant,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct JitterStats {
    pub late: u64,
    pub reordered: u64,
    /// Missing frames played without their packet and without redundancy.
    pub concealed: u64,
    /// Those of them followed by more of the same sentence. After the last word
    /// a few are played too, before it is clear that nothing more comes.
    pub gaps: u64,
    /// Missing frames rebuilt from Opus redundancy in the next packet.
    pub recovered: u64,
    /// Missing frames played from an exact copy in a later packet.
    pub copied: u64,
    /// Copies that arrived just after their (short) frame was concealed.
    pub late_copies: u64,
    pub held: u64,
    pub quiet_skips: u64,
    #[cfg(test)]
    pub trimmed_silence_samples: usize,
}

pub(crate) struct Speaker {
    decoder: Decoder,
    frame_samples: usize,
    pending_pcm: VecDeque<f32>,
    pub(crate) packets: BTreeMap<u64, Packet>,
    /// Copies of frames not received yet, from later packets: sequence to
    /// source timestamp and plain Opus packet.
    copies: BTreeMap<u64, (u64, Vec<u8>)>,
    /// Frames shorter than 10 ms concealed lately: a copy of one arriving
    /// after it played proves a longer wait would have played it.
    concealed_recently: VecDeque<u64>,
    /// Concealed since the last real packet: a gap, or the end of a sentence.
    maybe_gaps: u64,
    first_packet: Instant,
    pub(crate) last_received: Instant,
    next_deadline: Option<Instant>,
    expected: Option<(u64, u64)>,
    last_played: Option<u64>,
    last_packet_played: Option<(u64, u64)>,
    highest_received: u64,
    missing: usize,
    /// Guessed frames played while nothing newer had arrived. The source
    /// position did not move: late speech is still played after them, and lost
    /// speech is left out for them.
    waited: usize,
    last_held: bool,
    faded_out: bool,
    jitter_ms: u32,
    adaptation: Option<AdaptiveDelay>,
    actual_delay_us: u32,
    queue_floor: QueueFloor,
    pub(crate) stats: JitterStats,
    /// Every decoded source frame (sequence, samples) for the network bench.
    #[cfg(test)]
    trace: Option<Vec<(u64, Vec<f32>)>>,
}

impl Speaker {
    pub(crate) fn new(now: Instant) -> Result<Self, opus::Error> {
        Ok(Self {
            decoder: Decoder::new(AUDIO_SAMPLE_RATE, Channels::Mono)?,
            frame_samples: AUDIO_FRAME_SAMPLES,
            pending_pcm: VecDeque::with_capacity(AUDIO_FRAME_SAMPLES),
            packets: BTreeMap::new(),
            copies: BTreeMap::new(),
            concealed_recently: VecDeque::new(),
            maybe_gaps: 0,
            first_packet: now,
            last_received: now,
            next_deadline: None,
            expected: None,
            last_played: None,
            last_packet_played: None,
            highest_received: 0,
            missing: 0,
            waited: 0,
            last_held: false,
            faded_out: false,
            jitter_ms: 0,
            adaptation: None,
            actual_delay_us: crate::adaptive_audio::INITIAL_DELAY_MS * 1000,
            queue_floor: QueueFloor::default(),
            stats: JitterStats::default(),
            #[cfg(test)]
            trace: None,
        })
    }
    pub(crate) fn configure_adaptation(&mut self, enabled: bool) {
        if enabled != self.adaptation.is_some() {
            self.adaptation = enabled.then(AdaptiveDelay::default);
            self.expected = None;
            self.next_deadline = None;
            self.pending_pcm.clear();
            self.missing = 0;
            self.waited = 0;
            self.last_held = false;
            self.faded_out = false;
            if let Some((_, packet)) = self.packets.first_key_value() {
                self.first_packet = packet.received;
            }
        }
    }

    pub(crate) fn buffer_target_ms(&self, manual_ms: u32) -> u32 {
        match &self.adaptation {
            Some(policy) if self.expected.is_none() => policy.target_ms(),
            Some(_) => self.actual_delay_us.div_ceil(1000),
            None => manual_ms,
        }
    }
    // Legacy packets have no source clock. Keep compatibility without pretending their
    // recipient transport counter can identify source-frame loss.
    #[cfg(test)]
    pub(crate) fn push(&mut self, sequence: u64, bytes: Vec<u8>, now: Instant) {
        self.push_timed(
            sequence,
            sequence.saturating_mul(AUDIO_FRAME_SAMPLES as u64),
            false,
            bytes,
            now,
        );
        if let Some(packet) = self.packets.get_mut(&sequence) {
            packet.legacy = true;
        }
    }
    pub(crate) fn push_timed(
        &mut self,
        sequence: u64,
        timestamp: u64,
        restart: bool,
        bytes: Vec<u8>,
        now: Instant,
    ) {
        // Copies of earlier frames ride in the Opus padding; the new frame is
        // stored as the plain packet the sender's encoder produced.
        let (bytes, copies) = match redundancy::unpack(&bytes) {
            Some(unpacked) => (unpacked.primary, unpacked.copies),
            None => (bytes, Vec::new()),
        };
        let Ok(samples) = opus::packet::get_nb_samples(&bytes, AUDIO_SAMPLE_RATE) else {
            return;
        };
        if !matches!(samples, 120 | 240 | 480 | 960) {
            return;
        }
        // A new talkspurt after a mixer stall supersedes stale audio still
        // queued before the pause. Never let a reordered restart flush live speech.
        if restart && self.adaptation.is_some() && sequence > self.highest_received
            && now.saturating_duration_since(self.last_received) > Duration::from_millis(200)
            && self.last_packet_played.is_some_and(|(played, at)| sequence > played && timestamp > at)
        {
            self.packets.clear();
            self.copies.clear();
            self.concealed_recently.clear();
            self.pending_pcm.clear();
            self.expected = None;
            self.next_deadline = None;
            self.last_held = false;
        }
        if self.expected.is_none() && self.packets.is_empty() {
            self.frame_samples = samples;
        }
        if self.last_played.is_some_and(|played| sequence <= played) {
            // PLC advances deadlines for packets that may be intentional gated
            // silence rather than lost transmissions. A fresh talkspurt restart
            // may therefore overlap only those concealed sequence positions.
            // It must still follow the last real source packet and source clock.
            if restart
                && self
                    .last_packet_played
                    .is_some_and(|(played, at)| sequence > played && timestamp > at)
            {
                self.expected = None;
                self.next_deadline = None;
                self.last_played = self.last_packet_played.map(|(played, _)| played);
                self.packets
                    .retain(|seq, packet| *seq >= sequence && packet.timestamp >= timestamp);
            } else {
                self.stats.late += 1;
                if let Some(policy) = &mut self.adaptation {
                    // Include measured tail delays in the relative distribution,
                    // even when their audio has already missed its deadline.
                    policy.observe(timestamp, false, now);
                    policy.late_packet(now);
                }
                return;
            }
        }
        if self.packets.contains_key(&sequence) {
            return;
        }
        if let Some(policy) = &mut self.adaptation {
            policy.observe(timestamp, restart, now);
        }
        // A rebuilt encoder continues the source clock; any other restart is a
        // new talkspurt, which starts with a full buffer.
        let continues = !restart || self.expected == Some((sequence, timestamp));
        if self.waited > 0 && !continues && self.last_packet_played.is_some_and(|(_, at)| timestamp > at) {
            self.expected = None;
            self.next_deadline = None;
            self.waited = 0;
            self.packets.retain(|&queued, _| queued >= sequence);
        }
        // Its turn has passed, but it is played all the same.
        if self.waited > 0 && continues && self.last_played.is_some_and(|played| sequence == played.saturating_add(1)) {
            self.stats.late += 1;
            if let Some(policy) = &mut self.adaptation {
                policy.late_packet(now);
            }
        }
        if sequence < self.highest_received {
            self.stats.reordered += 1;
        }
        self.highest_received = self.highest_received.max(sequence);
        if self.expected.is_none() && self.packets.is_empty() {
            self.first_packet = now;
        }
        self.last_received = now;
        self.packets.insert(
            sequence,
            Packet {
                timestamp,
                restart,
                bytes,
                legacy: false,
                received: now,
            },
        );
        // Keep copies only for frames still to come that have not arrived.
        // A restart has nothing before it to copy.
        let mut late_copy = false;
        for (distance, copy) in copies.into_iter().filter(|_| !restart) {
            let back = u64::from(distance);
            let (Some(copy_sequence), Some(copy_timestamp)) = (
                sequence.checked_sub(back),
                timestamp.checked_sub(back * samples as u64),
            ) else {
                continue;
            };
            if let Some(at) = self
                .concealed_recently
                .iter()
                .position(|&concealed| concealed == copy_sequence)
                .filter(|_| {
                    self.waited > 0 || self.last_played.is_some_and(|played| copy_sequence <= played)
                })
            {
                // The sender's frame was here, just after its deadline: with
                // packets under 10 ms the copy rides one packet behind, which
                // the shortest buffer cannot always wait for.
                self.concealed_recently.remove(at);
                late_copy = true;
            }
            if self
                .last_played
                .is_some_and(|played| copy_sequence <= played)
                || self.packets.contains_key(&copy_sequence)
                || opus::packet::get_nb_samples(&copy, AUDIO_SAMPLE_RATE)
                    .map_or(true, |n| n != samples)
            {
                continue;
            }
            self.copies
                .entry(copy_sequence)
                .or_insert((copy_timestamp, copy));
        }
        while self.copies.len() > MAX_PACKETS {
            self.copies.pop_first();
        }
        if late_copy {
            self.stats.late_copies += 1;
            if let Some(policy) = &mut self.adaptation {
                policy.late_packet(now);
            }
        }
        let mut trimmed = false;
        while self.packets.len() > MAX_PACKETS
            || self
                .packets
                .values()
                .map(|packet| {
                    opus::packet::get_nb_samples(&packet.bytes, AUDIO_SAMPLE_RATE).unwrap_or(0)
                })
                .sum::<usize>()
                > AUDIO_FRAME_SAMPLES * 8
        {
            self.packets.pop_first();
            self.stats.late += 1;
            trimmed = true;
        }
        if trimmed {
            if let (Some((expected_seq, _)), Some((&first_seq, first))) =
                (self.expected, self.packets.first_key_value())
            {
                if first_seq > expected_seq {
                    // Catch-up overflow discarded the expected packet: jump cleanly
                    // to the oldest retained real packet instead of fabricating PLC
                    // and a silence cutout for frames we just trimmed.
                    self.expected = Some((first_seq, first.timestamp));
                    self.missing = 0;
                    self.last_held = false;
                    self.queue_floor = QueueFloor::default();
                    let _ = self.decoder.reset_state();
                }
            }
        }
    }
    /// Receive playout is independent of the microphone's frame-collection phase.
    /// An unprimed source becomes ready immediately when enough packets arrive;
    /// the configured target is an upper bound on its initial wait, not a second
    /// fixed delay after the packet-count threshold has already been reached.
    pub(crate) fn next_playout_deadline(&self, now: Instant, jitter_ms: u32) -> Option<Instant> {
        if self.jitter_ms == jitter_ms && self.expected.is_some() {
            return self.next_deadline;
        }
        if self.packets.is_empty() {
            return None;
        }
        let jitter_ms = self.buffer_target_ms(jitter_ms);
        if self.adaptation.is_some() && jitter_ms == crate::adaptive_audio::MIN_DELAY_MS {
            // The receive cushion is independent of the duration of a complete
            // Opus packet. A 20 ms packet can start playing 5 ms after arrival.
            return Some(self.first_packet + Duration::from_millis(u64::from(jitter_ms)));
        }
        let needed = (jitter_ms as usize * 48).div_ceil(self.frame_samples);
        if self.adaptation.is_some() && needed == 1 && self.packets.len() == 1 {
            // Even when a single 20 ms frame meets the target size, hold it
            // for 10 ms so mild arrival jitter on the next packet still lands
            // before its playout deadline instead of triggering PLC.
            Some(self.first_packet + Duration::from_millis(10))
        } else if self.packets.len() >= needed {
            Some(now)
        } else {
            Some(self.first_packet + Duration::from_millis(u64::from(jitter_ms)))
        }
    }
    pub(crate) fn render_quantum<const N: usize>(
        &mut self,
        now: Instant,
        output: &mut [f32; N],
        jitter_ms: u32,
    ) -> bool {
        // Keep the decoded tail through a sub-packet mixer slip. Discard it
        // after a whole source packet (at most 10 ms), or a buffer change,
        // so larger stalls still resume without playing stale decoded audio.
        let frame_time =
            Duration::from_micros(self.frame_samples as u64 * 1_000_000 / AUDIO_SAMPLE_RATE as u64);
        let pending_time = Duration::from_micros(
            self.pending_pcm.len() as u64 * 1_000_000 / AUDIO_SAMPLE_RATE as u64,
        );
        // next_deadline is for the next source packet, not the next fraction
        // already decoded. Otherwise a long stall inside a 20 ms packet could
        // appear short and retain its stale tail.
        let quantum_deadline = self
            .next_deadline
            .and_then(|deadline| deadline.checked_sub(pending_time));
        if self.jitter_ms != jitter_ms
            || quantum_deadline.is_some_and(|deadline| {
                now.saturating_duration_since(deadline) >= frame_time.min(SHORT_WORKER_STALL)
            })
        {
            self.pending_pcm.clear();
        }
        if self.pending_pcm.is_empty() {
            let stable_packet = self.adaptation.as_ref()
                .filter(|policy| policy.target_ms() == crate::adaptive_audio::MIN_DELAY_MS)
                .and_then(|_| self.packets.first_key_value())
                .map(|(&seq, packet)| (seq, packet.received));
            let mut decoded = [0.0; AUDIO_FRAME_SAMPLES];
            if !self.render(now, &mut decoded, jitter_ms) {
                output.fill(0.0);
                return false;
            }
            let mut keep = self.frame_samples;
            if let Some((seq, received)) = stable_packet {
                // Step down in whole mixer quanta, only inside decoded silence.
                // Never trim a word, a concealed frame or a replacement packet.
                if self.last_played == Some(seq) && !self.last_held && self.missing == 0
                    && self.actual_delay_us > crate::adaptive_audio::MIN_DELAY_MS * 1000
                    && near_silence(&decoded[..keep])
                {
                    let floor = Duration::from_millis(u64::from(crate::adaptive_audio::MIN_DELAY_MS));
                    let age = now.saturating_duration_since(received);
                    let quantum = Duration::from_micros(N as u64 * 1_000_000 / AUDIO_SAMPLE_RATE as u64);
                    if let Some(deadline) = self.next_deadline {
                        let mut trimmed = Duration::ZERO;
                        while keep >= 2 * N && N > 0 && age >= floor + trimmed + quantum {
                            keep -= N;
                            trimmed += quantum;
                        }
                        #[cfg(test)]
                        { self.stats.trimmed_silence_samples += self.frame_samples - keep; }
                        self.next_deadline = deadline.checked_sub(trimmed);
                        self.actual_delay_us = age.saturating_sub(trimmed).max(floor)
                            .min(Duration::from_micros(u64::from(self.actual_delay_us)))
                            .as_micros() as u32;
                    }
                }
            }
            self.pending_pcm.extend(&decoded[..keep]);
        }
        for sample in output {
            *sample = self.pending_pcm.pop_front().unwrap_or(0.0);
        }
        true
    }

    pub(crate) fn render(
        &mut self,
        now: Instant,
        output: &mut [f32; AUDIO_FRAME_SAMPLES],
        jitter_ms: u32,
    ) -> bool {
        output.fill(0.0);
        if let Some((_, packet)) = self.packets.first_key_value() {
            if let Ok(samples) = opus::packet::get_nb_samples(&packet.bytes, AUDIO_SAMPLE_RATE) {
                if !matches!(samples, 120 | 240 | 480 | 960) {
                    return false;
                }
                self.frame_samples = samples;
            }
        }
        let frame_samples = self.frame_samples;
        let frame_us = (frame_samples * 1_000_000 / AUDIO_SAMPLE_RATE as usize) as u32;
        let frame_time = Duration::from_micros(u64::from(frame_us));
        let output = &mut output[..frame_samples];
        if self.jitter_ms != jitter_ms {
            self.jitter_ms = jitter_ms;
            self.next_deadline = None;
            self.expected = None;
        }
        if let Some(policy) = self.adaptation.as_ref().filter(|_| {
            self.next_deadline
                .is_some_and(|deadline| now.saturating_duration_since(deadline) >= frame_time * 4)
        }) {
            // A locally stalled worker must resume near the newest available
            // source time instead of playing its bounded but stale backlog.
            let keep = (policy.target_ms() * 1000).div_ceil(frame_us) as usize;
            while self.packets.len() > keep {
                self.packets.pop_first();
                self.stats.late += 1;
            }
            self.expected = None;
            self.next_deadline = None;
            self.first_packet = self
                .packets
                .first_key_value()
                .map_or(now, |(_, packet)| packet.received);
            let _ = self.decoder.reset_state();
        }
        // A fresh talkspurt adopts the learned target at its own receive time.
        // It never copies or resets a transport/replay counter. A restart that
        // continues the source clock exactly is a rebuilt encoder mid-sentence
        // (loss recovery switching, a packet size change), not a talkspurt:
        // playout keeps its timing and only the decoder is reset below.
        if self.adaptation.is_some() && self.expected.is_some() {
            if let (Some((&sequence, first)), Some((played, at))) =
                (self.packets.first_key_value(), self.last_packet_played)
            {
                let continues = self.expected == Some((sequence, first.timestamp));
                if first.restart
                    && !continues
                    && sequence >= self.expected.unwrap().0
                    && sequence > played
                    && first.timestamp > at
                {
                    self.expected = None;
                    self.next_deadline = None;
                    self.first_packet = first.received;
                }
            }
        }
        if self.expected.is_none() {
            let Some(deadline) = self.next_playout_deadline(now, jitter_ms) else {
                return false;
            };
            if now < deadline {
                return false;
            }
            let Some((&sequence, first)) = self.packets.first_key_value() else {
                return false;
            };
            self.expected = Some((sequence, first.timestamp));
            self.actual_delay_us = self.adaptation.as_ref().map_or(jitter_ms * 1000, |policy| {
                if policy.target_ms() == crate::adaptive_audio::MIN_DELAY_MS {
                    return policy.target_ms() * 1000;
                }
                // Holds and quiet skips operate on whole source packets.
                // Align accounting so 20 ms peers cannot oscillate below
                // the learned floor or overshoot the 80 ms ceiling.
                (policy.target_ms() * 1000).div_ceil(frame_us) * frame_us
            });
            self.next_deadline = Some(now);
            self.missing = 0;
            self.waited = 0;
            self.queue_floor = QueueFloor::default();
        }
        let deadline = self.next_deadline.unwrap();
        if now < deadline {
            return false;
        }
        // A stalled worker must not rush a backlog through the device to catch up.
        self.next_deadline = Some(if now.saturating_duration_since(deadline) >= frame_time {
            now + frame_time
        } else {
            deadline + frame_time
        });
        let (mut sequence, mut timestamp) = self.expected.unwrap();
        if let Some((&first_sequence, first)) = self.packets.first_key_value() {
            if first.legacy && first_sequence >= sequence {
                sequence = first_sequence;
                timestamp = first.timestamp;
            } else if first.restart && first_sequence >= sequence {
                sequence = first_sequence;
                timestamp = first.timestamp;
                let _ = self.decoder.reset_state();
                self.missing = 0;
                self.queue_floor = QueueFloor::default();
            } else if first_sequence == sequence
                && first.timestamp > timestamp.saturating_add(frame_samples as u64)
            {
                // Contiguous source sequence with a clock gap is deliberate gated silence.
                timestamp = first.timestamp;
                let _ = self.decoder.reset_state();
            }
        }
        // Something newer came instead of what was waited for: that is lost,
        // and the guesses already played stood in for it.
        while self.waited > 0
            && !self.copies.contains_key(&sequence)
            && self.packets.first_key_value().is_some_and(|(&first, packet)| {
                first > sequence
                    && !packet.restart
                    && packet.timestamp == timestamp.saturating_add((first - sequence).saturating_mul(frame_samples as u64))
            })
        {
            self.waited -= 1;
            self.actual_delay_us = self.actual_delay_us.saturating_sub(frame_us);
            self.last_played = Some(sequence);
            sequence += 1;
            timestamp = timestamp.saturating_add(frame_samples as u64);
            self.expected = Some((sequence, timestamp));
        }
        self.queue_floor.observe(self.packets.len(), now);
        // When packets are arriving behind their deadline, buy one codec frame
        // of room with concealment. Keep the source position so the real packet
        // can still play once it arrives. If a catch-up burst already filled the
        // queue to the new target depth, adopt the target immediately without
        // injecting synthetic PLC mid-speech; otherwise never inject back-to-back
        // hold PLC frames on short packets.
        if self
            .packets
            .first_key_value()
            .is_some_and(|(&next, packet)| next >= sequence && !packet.restart)
        {
            if let Some(policy) = &mut self.adaptation {
                if policy.target_ms() * 1000 > self.actual_delay_us
                    && self.actual_delay_us + frame_us <= crate::adaptive_audio::MAX_DELAY_MS * 1000
                {
                    let wanted_delay_us = ((policy.target_ms() * 1000).div_ceil(frame_us)
                        * frame_us)
                        .min(crate::adaptive_audio::MAX_DELAY_MS * 1000);
                    let wanted_packets = (wanted_delay_us / frame_us).max(1) as usize;
                    let queued_ahead = self
                        .packets
                        .range((std::ops::Bound::Excluded(sequence), std::ops::Bound::Unbounded))
                        .count();
                    if queued_ahead >= wanted_packets {
                        self.actual_delay_us = wanted_delay_us;
                        self.last_held = false;
                    } else if !self.last_held {
                        self.actual_delay_us += frame_us;
                        self.stats.held += 1;
                        self.last_held = true;
                        return self
                            .decoder
                            .decode_float(&[], output, false)
                            .is_ok_and(|n| n == frame_samples);
                    }
                }
            }
        }
        self.last_held = false;
        let mut decoded_restart = false;
        let mut fade_in = false;
        let copy = self
            .copies
            .remove(&sequence)
            .filter(|(at, _)| *at == timestamp && !self.packets.contains_key(&sequence));
        let decoded = if let Some(packet) = self.packets.remove(&sequence) {
            decoded_restart = packet.restart;
            self.missing = 0;
            // Speech right after a guess: do not guess again to grow the buffer.
            self.last_held = std::mem::take(&mut self.waited) > 0;
            self.concealed_recently.retain(|&concealed| concealed != sequence);
            if self.faded_out {
                self.faded_out = false;
                if !decoded_restart {
                    let _ = self.decoder.reset_state();
                }
                fade_in = true;
            }
            timestamp = packet.timestamp;
            self.last_packet_played = Some((sequence, timestamp));
            let gaps = std::mem::take(&mut self.maybe_gaps);
            if !decoded_restart {
                self.stats.gaps += gaps;
            }
            self.decoder.decode_float(&packet.bytes, output, false)
        } else if let Some((_, copy)) = copy {
            // The sender's own encoded frame from a later packet: it decodes
            // exactly as the lost packet would have, so it is not a guess.
            self.missing = 0;
            self.waited = 0;
            if self.faded_out {
                self.faded_out = false;
                let _ = self.decoder.reset_state();
                fade_in = true;
            }
            self.stats.copied += 1;
            self.stats.gaps += std::mem::take(&mut self.maybe_gaps);
            self.last_packet_played = Some((sequence, timestamp));
            self.decoder.decode_float(&copy, output, false)
        } else {
            self.missing += 1;
            let max_missing = (30_000 / frame_us as usize).clamp(3, 8);
            if self.missing > max_missing {
                self.expected = None;
                self.next_deadline = None;
                self.first_packet = now;
                self.faded_out = true;
                return false;
            }
            // Recover from an already queued successor when the sender supplied
            // Opus redundancy. Never wait for it or consume its normal playout.
            // Without redundant data Opus performs ordinary concealment. Source
            // continuity excludes gated silence, restarts and duration changes.
            // The successor's redundancy is for exactly this frame, so the last
            // frame of a short burst is rebuilt too.
            let successor = sequence
                .checked_add(1)
                .and_then(|next| self.packets.get(&next))
                .filter(|packet| {
                    !packet.restart
                        && !packet.legacy
                        && packet.timestamp == timestamp.saturating_add(frame_samples as u64)
                        && opus::packet::get_nb_samples(&packet.bytes, AUDIO_SAMPLE_RATE)
                            .is_ok_and(|samples| samples == frame_samples)
                });
            let recovered = successor.is_some_and(|packet| carries_redundancy(&packet.bytes));
            if recovered {
                self.stats.recovered += 1;
            } else {
                self.stats.concealed += 1;
                self.maybe_gaps += 1;
                if frame_samples < 480 {
                    if self.concealed_recently.len() >= 8 {
                        self.concealed_recently.pop_front();
                    }
                    self.concealed_recently.push_back(sequence.saturating_add(self.waited as u64));
                }
            }
            // Nothing newer is here either, so this is late rather than lost.
            // Throwing it away when it comes would turn every packet of a
            // slower connection into a guess, which sounds like a robot.
            let wait = self.packets.is_empty()
                && self.actual_delay_us + frame_us <= MAX_LATE_DELAY_MS * 1000;
            let result = if let Some(next) = successor {
                self.decoder.decode_float(&next.bytes, output, true)
            } else {
                self.decoder.decode_float(&[], output, false)
            };
            if !recovered && self.missing == max_missing && result.as_ref().is_ok_and(|&n| n == frame_samples) {
                let len = output.len() as f32;
                for (i, sample) in output.iter_mut().enumerate() {
                    *sample *= 1.0 - (i as f32 + 1.0) / len;
                }
            }
            if wait {
                self.waited += 1;
                self.actual_delay_us += frame_us;
                return result.is_ok_and(|n| n == frame_samples);
            }
            result
        };
        if fade_in && decoded.as_ref().is_ok_and(|&n| n == frame_samples) {
            let ramp = frame_samples.min(120);
            for (i, sample) in output[..ramp].iter_mut().enumerate() {
                *sample *= (i as f32 + 1.0) / ramp as f32;
            }
        }
        // Recover one frame only at an already decoded quiet interval, with a
        // contiguous queued successor. Decode both packets for Opus continuity;
        // omit the interval below the amplitude threshold without speeding up.
        // Either the adaptive target fell, or more packets have stood in the
        // queue for a whole window than the fixed or adaptive target needs.
        let target_ms = self
            .adaptation
            .as_ref()
            .map_or(jitter_ms, AdaptiveDelay::target_ms);
        let target_packets = (target_ms * 1000).div_ceil(frame_us).max(1) as usize;
        let above_target = self.adaptation.as_ref().is_some_and(|policy| {
            self.actual_delay_us.saturating_sub(frame_us)
                >= (policy.target_ms() * 1000).div_ceil(frame_us) * frame_us
        });
        let standing_queue = self
            .queue_floor
            .standing()
            .is_some_and(|floor| floor > target_packets);
        let shrink = decoded.as_ref().is_ok_and(|&n| n == frame_samples)
            && ((decoded_restart && self.packets.len() >= target_packets)
                || above_target
                || standing_queue)
            && self.missing == 0
            && near_silence(output)
            && sequence
                .checked_add(1)
                .and_then(|next| self.packets.get(&next))
                .is_some_and(|packet| {
                    (self.adaptation.is_none() || target_ms != crate::adaptive_audio::MIN_DELAY_MS
                        || now.saturating_duration_since(packet.received) >= Duration::from_millis(u64::from(target_ms)))
                        && !packet.restart
                        && !packet.legacy
                        && packet.timestamp == timestamp.saturating_add(frame_samples as u64)
                });
        let decoded = if shrink {
            sequence += 1;
            let packet = self.packets.remove(&sequence).unwrap();
            timestamp = packet.timestamp;
            self.last_packet_played = Some((sequence, timestamp));
            if above_target {
                self.actual_delay_us = self.actual_delay_us.saturating_sub(frame_us);
            } else if self.adaptation.is_none() {
                self.actual_delay_us = self.actual_delay_us.saturating_sub(frame_us).max(jitter_ms * 1000);
            }
            self.queue_floor.removed_one();
            self.stats.quiet_skips += 1;
            self.decoder.decode_float(&packet.bytes, output, false)
        } else {
            decoded
        };
        self.last_played = Some(sequence);
        while self
            .copies
            .first_key_value()
            .is_some_and(|(&copied, _)| copied <= sequence)
        {
            self.copies.pop_first();
        }
        self.expected = sequence
            .checked_add(1)
            .map(|next| (next, timestamp.saturating_add(frame_samples as u64)));
        match decoded {
            Ok(n) if n == frame_samples => {
                #[cfg(test)]
                if let Some(trace) = &mut self.trace {
                    trace.push((sequence, output.to_vec()));
                }
                true
            }
            _ => {
                output.fill(0.0);
                false
            }
        }
    }
}

/// Deterministic network profiles for the receive path. Real Opus packets go
/// through the real `Speaker` on a simulated clock (1 ms ticks, 5 ms mixer
/// quanta), like `stable_ten_ms_path_starts_ten_ms_earlier_without_losing_audio`.
/// No devices, sockets or wall-clock sleeps.
#[cfg(test)]
pub(crate) mod network_profiles {
    use super::*;
    use crate::audio_settings::LossRecovery;
    use crate::voice_quality::{ArrivalStats, LossRecoveryPolicy, RedundancyPolicy};

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct NetworkProfile {
        pub name: &'static str,
        /// Fixed one-way network delay.
        pub one_way_ms: u32,
        /// Extra queueing delay per packet, drawn evenly from 0 to this value.
        /// Packets keep their order unless `reorder_pct` swaps them.
        pub jitter_ms: u32,
        /// Share of packets that never arrive, 0–100.
        pub loss_pct: f32,
        /// Share of packets that arrive just after their successor, 0–100.
        pub reorder_pct: f32,
        /// Packets lost together in one loss event.
        pub burst_len: u32,
    }

    pub(crate) const PROFILES: [NetworkProfile; 5] = [
        NetworkProfile {
            name: "lan_wired",
            one_way_ms: 5,
            jitter_ms: 0,
            loss_pct: 0.0,
            reorder_pct: 0.0,
            burst_len: 1,
        },
        NetworkProfile {
            name: "wifi_good",
            one_way_ms: 8,
            jitter_ms: 5,
            loss_pct: 0.5,
            reorder_pct: 0.0,
            burst_len: 1,
        },
        NetworkProfile {
            name: "wifi_busy",
            one_way_ms: 10,
            jitter_ms: 20,
            loss_pct: 3.0,
            reorder_pct: 0.0,
            burst_len: 2,
        },
        NetworkProfile {
            name: "dsl_far",
            one_way_ms: 40,
            jitter_ms: 10,
            loss_pct: 1.0,
            reorder_pct: 0.0,
            burst_len: 1,
        },
        NetworkProfile {
            name: "mobile_hotspot",
            one_way_ms: 30,
            jitter_ms: 40,
            loss_pct: 5.0,
            reorder_pct: 2.0,
            burst_len: 1,
        },
    ];

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(crate) struct ReceiveReport {
        /// Frames played without their own packet and without redundancy.
        pub concealed: u64,
        /// Missing frames rebuilt from the next packet's redundancy.
        pub recovered: u64,
        pub late: u64,
        pub held: u64,
        /// Simulated time of the first audible output; packet 1 leaves at 10 ms.
        pub first_playout_ms: Option<u64>,
        /// Output samples from the first playout until the last source frame.
        pub rendered_samples: usize,
        pub trimmed_silence_samples: usize,
        /// Output quanta with no audio between first playout and the last frame.
        pub silent_gaps: u64,
        /// Packets the network dropped.
        pub lost: u64,
        /// When the sender first turned loss recovery on.
        pub recovery_on_ms: Option<u64>,
        /// Sent packets that carry redundancy for the frame before them.
        pub redundant_packets: u64,
        /// Near-silent frames left out to shorten a standing queue.
        pub quiet_skips: u64,
        /// Missing frames played from a copy in a later packet.
        pub copied: u64,
        /// Sent packets that carry copies of earlier frames.
        pub copy_packets: u64,
        /// When the sender first turned packet redundancy on.
        pub redundancy_on_ms: Option<u64>,
        /// Opus payload sent, framing and copies included.
        pub payload_bytes: u64,
        /// Opus payload sent while copies were on, and those packets' time.
        pub payload_on_bytes: u64,
        pub on_ms: u64,
        /// The bench's log-spectral distance of the played speech, 1/100 dB.
        pub lsd_centi_db: i32,
        /// The bench's segmental SNR of the played speech, 1/100 dB.
        pub segsnr_centi_db: i32,
        /// Receive buffering in use at the end of the run.
        pub final_delay_ms: u32,
        /// Concealed audio in µs, and how many separate stretches it made.
        pub concealed_us: u64,
        pub dropouts: u64,
        /// Receive buffering summed over every played 5 ms quantum.
        pub delay_us_sum: u64,
        pub delay_samples: u64,
        /// Packets sent, their audio and the encoder lookahead, summed.
        pub packets_sent: u64,
        pub packet_samples_sum: u64,
        pub lookahead_samples_sum: u64,
        /// Time with copies on, in µs (`on_ms` rounds it).
        pub on_us: u64,
        /// 10 ms packets lost while the alternative had switched to them.
        pub lost_switched: u64,
    }

    /// splitmix64: a fixed seed gives the same network on every run.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Arrival time in µs for each packet (index = sequence - 1), or None if lost.
    /// Drawn before any audio is encoded, so every sender mode sees one network.
    fn network(profile: &NetworkProfile, packets: u64, interval_us: u64) -> Vec<Option<u64>> {
        let seed = profile.name.bytes().fold(0x5EED_D00D_u64, |seed, byte| {
            seed.rotate_left(8) ^ u64::from(byte)
        });
        let mut rng = Rng(seed);
        let start = f64::from(profile.loss_pct) / 100.0 / f64::from(profile.burst_len.max(1));
        let mut burst = 0;
        let mut previous = 0;
        let mut arrivals: Vec<Option<u64>> = (1..=packets)
            .map(|sequence| {
                let sent = sequence * interval_us;
                let jitter = (rng.unit() * f64::from(profile.jitter_ms) * 1000.0) as u64;
                let lost = if burst > 0 {
                    burst -= 1;
                    true
                } else if rng.unit() < start {
                    burst = profile.burst_len.saturating_sub(1);
                    true
                } else {
                    false
                };
                // One queue: a packet never overtakes the one sent before it.
                let arrival = (sent + u64::from(profile.one_way_ms) * 1000 + jitter).max(previous);
                previous = arrival;
                (!lost).then_some(arrival)
            })
            .collect();
        for index in 0..arrivals.len().saturating_sub(1) {
            if rng.unit() * 100.0 < f64::from(profile.reorder_pct) {
                if let (Some(_), Some(next)) = (arrivals[index], arrivals[index + 1]) {
                    arrivals[index] = Some(next + 500);
                }
            }
        }
        arrivals
    }

    impl ReceiveReport {
        /// Mean receive buffering while playing, in ms.
        pub(crate) fn mean_buffer_ms(&self) -> f32 {
            self.delay_us_sum as f32 / self.delay_samples.max(1) as f32 / 1000.0
        }
        /// Mean packet length plus encoder lookahead, in ms: the send side
        /// of the delay, before the network and the receive buffer.
        pub(crate) fn mean_send_ms(&self) -> f32 {
            (self.packet_samples_sum + self.lookahead_samples_sum) as f32
                / self.packets_sent.max(1) as f32
                / 48.0
        }
    }

    /// The factory sender setting.
    pub(crate) fn simulate(profile: &NetworkProfile, packets: u64) -> ReceiveReport {
        simulate_with(profile, packets, LossRecovery::default())
    }

    /// Round 1's figures: 10 ms packets at 96 kbit/s, no packet redundancy.
    pub(crate) fn simulate_with(
        profile: &NetworkProfile,
        packets: u64,
        choice: LossRecovery,
    ) -> ReceiveReport {
        run(
            profile,
            packets as f32 / 100.0,
            Sender {
                recovery: choice,
                ..Sender::new(480, 96)
            },
        )
    }

    /// Packet redundancy as the sender may use it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) enum Redundancy {
        Off,
        /// Switched as the call worker does (`LossRecovery::copies`): from
        /// 10 ms on measured loss runs, below 10 ms on any measured loss.
        Automatic(redundancy::Plan),
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct Sender {
        /// Samples per packet at 48 kHz: 120, 240, 480 or 960.
        pub packet_samples: usize,
        pub bitrate_kbps: u32,
        pub recovery: LossRecovery,
        pub redundancy: Redundancy,
        /// A manual receive buffer instead of the factory Automatic one.
        pub fixed_buffer_ms: Option<u32>,
        /// The alternative to copies for short packets: while recovery is
        /// wanted, send 10 ms packets with Opus FEC instead. Best case: the
        /// switch needs no restart and the listener keeps decoding.
        pub switch_to_10ms: bool,
        /// One-sided paths: the network the sender's own incoming voice
        /// crosses. `None` is the symmetric path (the same network).
        pub reverse: Option<NetworkProfile>,
        /// The listener reports its loss on the sender's voice (on its
        /// capability notes, here every 500 ms).
        pub feedback: bool,
    }

    impl Sender {
        pub(crate) fn new(packet_samples: usize, bitrate_kbps: u32) -> Self {
            Self {
                packet_samples,
                bitrate_kbps,
                recovery: LossRecovery::Automatic,
                redundancy: Redundancy::Off,
                fixed_buffer_ms: None,
                switch_to_10ms: false,
                reverse: None,
                feedback: false,
            }
        }
    }

    /// Mean speech quality of what was played against the clean talker, by
    /// the audio bench's metrics. `positions[sequence - 1]` is each packet's
    /// source timestamp and encoder lookahead.
    pub(crate) fn speech_quality(
        clean: &[f32],
        trace: &[(u64, Vec<f32>)],
        positions: &[(usize, usize)],
    ) -> crate::audio_bench::Metrics {
        let mut played = vec![0.0f32; clean.len() + 960];
        for (sequence, samples) in trace {
            let Some(&(timestamp, lookahead)) = positions.get(*sequence as usize - 1) else {
                continue;
            };
            // Opus output lags its input by the encoder's lookahead, which
            // changes when recovery switches the encoder mode.
            let Some(start) = timestamp.checked_sub(lookahead) else {
                continue;
            };
            for (offset, sample) in samples.iter().enumerate() {
                if let Some(slot) = played.get_mut(start + offset) {
                    *slot = *sample;
                }
            }
        }
        crate::audio_bench::metrics(clean, clean, &played, 0)
    }

    /// The sender decides recovery and redundancy from the loss the receiver
    /// measures: the simulated path is symmetric, which is what a real
    /// sender assumes when it uses its own incoming loss. With `reverse` the
    /// sender measures its own incoming path instead, and with `feedback`
    /// it also hears the listener's report.
    pub(crate) fn run(profile: &NetworkProfile, seconds: f32, sender: Sender) -> ReceiveReport {
        let origin = Instant::now();
        let base = sender.packet_samples;
        let interval_us = base as u64 * 1_000_000 / 48_000;
        // 1 ms for 10 and 20 ms packets (the earlier figures), finer below.
        let step_us = if interval_us.is_multiple_of(1000) { 1000 } else { 500 };
        let slots = (seconds * 1_000_000.0) as u64 / interval_us;
        // The network decides each base-length slot; a longer packet takes
        // the fate of the slot in which it is sent.
        let fate = network(profile, slots, interval_us);
        // The sender's own incoming voice: 10 ms packets from the listener.
        let mut reverse_arrivals: Vec<(u64, u64)> = sender
            .reverse
            .map(|reverse| network(&reverse, (seconds * 100.0) as u64, 10_000))
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .filter_map(|(index, arrival)| arrival.map(|at| (at, index as u64 + 1)))
            .collect();
        reverse_arrivals.sort_unstable();
        // The audio bench's talker and seed: syllables, formants and short
        // pauses, sent continuously as with an open voice gate.
        let speech = crate::voice_test_signals::talker(seconds, (105.0, 135.0), 13, 0.3);
        let mut policy = LossRecoveryPolicy::default();
        let mut redundancy_policy = RedundancyPolicy::default();
        let plan = match sender.redundancy {
            Redundancy::Off => redundancy::plan_for(base),
            Redundancy::Automatic(plan) => plan,
        };
        let mut fec = sender.recovery.active(false, base);
        let mut redundant = false;
        let mut encoder =
            crate::audio_settings::make_voice_encoder_with_recovery(sender.bitrate_kbps, fec)
                .unwrap();
        let mut history = redundancy::History::default();
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.trace = Some(Vec::new());
        // Factory receive setting: Automatic with a 10 ms manual fallback,
        // unless the bench asks for a fixed buffer.
        speaker.configure_adaptation(sender.fixed_buffer_ms.is_none());
        let buffer_ms = sender.fixed_buffer_ms.unwrap_or(10);
        let mut stats = ArrivalStats::new(origin);
        let mut reverse_stats = ArrivalStats::new(origin);
        let mut reported: Option<crate::voice_quality::Bursts> = None;
        let mut in_flight: Vec<(u64, u64, u64, bool, Vec<u8>)> = Vec::new();
        let mut positions: Vec<(usize, usize)> = Vec::new();
        let mut report = ReceiveReport {
            lost: fate.iter().filter(|arrival| arrival.is_none()).count() as u64,
            ..ReceiveReport::default()
        };
        let mut encoded = [0u8; 1500];
        let total_samples = slots as usize * base;
        let mut cursor = 0usize; // next source sample to encode
        let mut sequence = 0u64;
        let mut current = base;
        let mut done = false;
        let mut tick_us = 0u64;
        let mut concealed_before = 0;
        let mut concealing = false;
        let mut reverse_next = 0usize;
        while !done && tick_us <= slots * interval_us + 2_000_000 {
            let now = origin + Duration::from_micros(tick_us);
            // The listener's own voice reaching the sender.
            while reverse_arrivals
                .get(reverse_next)
                .is_some_and(|&(arrival, _)| arrival <= tick_us)
            {
                let (arrival, sequence) = reverse_arrivals[reverse_next];
                reverse_stats.observe(
                    sequence,
                    (sequence - 1) * 480,
                    sequence == 1,
                    origin + Duration::from_micros(arrival),
                );
                reverse_next += 1;
            }
            if sender.feedback && tick_us.is_multiple_of(500_000) {
                reported = stats
                    .bursts(now)
                    .filter(|bursts| bursts.expected >= LOSS_EVIDENCE && bursts.loss_percent > 0.0);
            }
            // Send whenever the next packet's last sample has been captured.
            let due = (cursor + current) as u64 * 1_000_000 / 48_000;
            if cursor < total_samples && tick_us >= due && tick_us.is_multiple_of(step_us) {
                let (quality, bursts) = if sender.reverse.is_some() {
                    (reverse_stats.quality(now), reverse_stats.bursts(now))
                } else {
                    (stats.quality(now), stats.bursts(now))
                };
                let (quality, bursts) = match reported {
                    Some(heard) => (
                        crate::voice_quality::worst(quality.into_iter().chain([heard.quality()])),
                        Some(bursts.map_or(heard, |own| {
                            if own.loss_percent >= heard.loss_percent { own } else { heard }
                        })),
                    ),
                    None => (quality, bursts),
                };
                let high_loss = policy.observe(quality, now);
                let loss_runs = redundancy_policy.observe(bursts, now);
                sequence += 1;
                let restart = sequence == 1;
                // The packet length for this packet: 10 ms with FEC while
                // the alternative wants recovery, from a 10 ms boundary.
                let wants_switch = sender.switch_to_10ms
                    && base < 480
                    && sender.recovery != LossRecovery::Off
                    && (high_loss || sender.recovery == LossRecovery::Always);
                current = if cursor.is_multiple_of(480) && wants_switch && cursor + 480 <= total_samples {
                    480
                } else {
                    base
                };
                let samples = current;
                let wanted_redundant = match sender.redundancy {
                    Redundancy::Off => false,
                    Redundancy::Automatic(_) => {
                        sender.recovery.copies(high_loss, loss_runs, samples)
                    }
                };
                let plan = if samples == base { plan } else { redundancy::plan_for(samples) };
                let wanted_fec = sender.recovery.active(high_loss, samples)
                    && (!wanted_redundant || plan.keep_fec);
                if sender.recovery.active(high_loss, samples) || wants_switch {
                    report.recovery_on_ms.get_or_insert(tick_us / 1000);
                }
                if wanted_redundant && !redundant {
                    report.redundancy_on_ms.get_or_insert(tick_us / 1000);
                }
                // Switching rebuilds the encoder without a restart flag, as
                // the call worker does: the listener keeps decoding.
                if wanted_fec != fec {
                    fec = wanted_fec;
                    encoder = crate::audio_settings::make_voice_encoder_with_recovery(
                        sender.bitrate_kbps,
                        fec,
                    )
                    .unwrap();
                }
                let bitrate = if wanted_redundant {
                    plan.primary_kbps(sender.bitrate_kbps, samples)
                } else {
                    sender.bitrate_kbps
                };
                encoder
                    .set_bitrate(opus::Bitrate::Bits(bitrate as i32 * 1000))
                    .unwrap();
                redundant = wanted_redundant;
                let lookahead = encoder.get_lookahead().unwrap() as usize;
                positions.push((cursor, lookahead));
                let size = encoder
                    .encode_float(&speech[cursor..cursor + samples], &mut encoded)
                    .unwrap();
                report.redundant_packets += u64::from(carries_redundancy(&encoded[..size]));
                let timestamp = cursor as u64;
                let sent = history
                    .frame(
                        &encoded[..size],
                        sequence,
                        timestamp,
                        restart,
                        redundant.then_some(plan),
                        1400,
                    )
                    .to_vec();
                report.payload_bytes += sent.len() as u64;
                report.packets_sent += 1;
                report.packet_samples_sum += samples as u64;
                report.lookahead_samples_sum += lookahead as u64;
                if redundant {
                    report.payload_on_bytes += sent.len() as u64;
                    report.on_us += samples as u64 * 1_000_000 / 48_000;
                }
                report.copy_packets += u64::from(
                    redundancy::unpack(&sent).is_some_and(|unpacked| !unpacked.copies.is_empty()),
                );
                cursor += samples;
                // The fate of the slot holding this packet's last sample.
                let slot = cursor / base - 1;
                if let Some(arrival) = fate[slot] {
                    in_flight.push((arrival, sequence, timestamp, restart, sent));
                } else if samples != base {
                    report.lost_switched += 1;
                }
            }
            in_flight.sort_by_key(|&(arrival, sequence, ..)| (arrival, sequence));
            while in_flight
                .first()
                .is_some_and(|&(arrival, ..)| arrival <= tick_us)
            {
                let (arrival, sequence, timestamp, restart, bytes) = in_flight.remove(0);
                let at = origin + Duration::from_micros(arrival);
                stats.observe(sequence, timestamp, restart, at);
                let late = speaker.stats.late;
                speaker.push_timed(sequence, timestamp, restart, bytes, at);
                for _ in late..speaker.stats.late {
                    stats.late(at);
                }
            }
            // The mixer's quantum: 5 ms as in the earlier figures, 2.5 ms
            // (the call worker's own) for 2.5 ms packets.
            let quantum_us = if base < 240 { 2500 } else { 5000 };
            if tick_us.is_multiple_of(quantum_us) {
                let (played, length) = if quantum_us == 2500 {
                    let mut output = [0.0; 120];
                    let played = speaker.render_quantum(now, &mut output, buffer_ms);
                    assert!(output.iter().all(|sample| sample.is_finite()));
                    (played, output.len())
                } else {
                    let mut output = [0.0; 240];
                    let played = speaker.render_quantum(now, &mut output, buffer_ms);
                    assert!(output.iter().all(|sample| sample.is_finite()));
                    (played, output.len())
                };
                if played {
                    report.first_playout_ms.get_or_insert(tick_us / 1000);
                    report.rendered_samples += length;
                    report.delay_us_sum += u64::from(speaker.actual_delay_us);
                    report.delay_samples += 1;
                } else if report.first_playout_ms.is_some() {
                    report.silent_gaps += 1;
                }
                let concealed = speaker.stats.concealed;
                if concealed > concealed_before {
                    report.concealed_us += (concealed - concealed_before)
                        * speaker.frame_samples as u64
                        * 1_000_000
                        / 48_000;
                    if !concealing {
                        report.dropouts += 1;
                    }
                    concealing = true;
                } else {
                    concealing = false;
                }
                concealed_before = concealed;
                done = speaker.last_played.is_some_and(|played| played >= sequence)
                    && cursor >= total_samples
                    && speaker.pending_pcm.is_empty();
            }
            tick_us += step_us;
        }
        assert!(done, "{}: the last source frame never played", profile.name);
        report.concealed = speaker.stats.concealed;
        report.recovered = speaker.stats.recovered;
        report.copied = speaker.stats.copied;
        report.late = speaker.stats.late;
        report.held = speaker.stats.held;
        report.quiet_skips = speaker.stats.quiet_skips;
        report.trimmed_silence_samples = speaker.stats.trimmed_silence_samples;
        report.final_delay_ms = speaker.actual_delay_us / 1000;
        report.on_ms = report.on_us / 1000;
        let quality = speech_quality(&speech, speaker.trace.as_ref().unwrap(), &positions);
        report.lsd_centi_db = (quality.lsd_db * 100.0).round() as i32;
        report.segsnr_centi_db = (quality.speech_segsnr_db * 100.0).round() as i32;
        report
    }

    /// Packets in a window before a listener's loss figure counts.
    const LOSS_EVIDENCE: u64 = crate::voice_quality::LOSS_EVIDENCE_PACKETS;
}

#[cfg(test)]
mod tests {
    use super::*;
    use opus::{Application, Encoder};
    fn packet() -> Vec<u8> {
        let mut encoder =
            Encoder::new(AUDIO_SAMPLE_RATE, Channels::Mono, Application::LowDelay).unwrap();
        let mut bytes = [0; 400];
        let n = encoder
            .encode_float(&[0.1; AUDIO_FRAME_SAMPLES], &mut bytes)
            .unwrap();
        bytes[..n].to_vec()
    }

    fn preroll_fixture(amplitude: f32, count: u64) -> Speaker {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        for sequence in 0..count {
            let pcm = vec![if sequence == 0 { amplitude } else { 0.0 }; 480];
            speaker.push_timed(
                sequence,
                sequence * 480,
                sequence == 0,
                encoder.encode_vec_float(&pcm, 1500).unwrap(),
                now,
            );
        }
        speaker
    }

    #[test]
    fn a_silent_preroll_packet_is_skipped_at_talk_start() {
        let mut speaker = preroll_fixture(0.0, 2);
        let mut output = [0.0; AUDIO_FRAME_SAMPLES];
        assert!(speaker.render(speaker.first_packet, &mut output, 10));
        assert_eq!(speaker.stats.quiet_skips, 1);
        assert_eq!(speaker.last_played, Some(1));
    }

    #[test]
    fn a_quiet_word_onset_in_the_preroll_is_kept() {
        let mut speaker = preroll_fixture(0.005, 2);
        let mut output = [0.0; AUDIO_FRAME_SAMPLES];
        assert!(speaker.render(speaker.first_packet, &mut output, 10));
        assert_eq!(speaker.stats.quiet_skips, 0);
        assert!(!near_silence(&output[..480]));
        assert_eq!(speaker.last_played, Some(0));
    }

    #[test]
    fn only_one_preroll_skip_per_talkspurt() {
        let mut speaker = preroll_fixture(0.0, 3);
        let mut output = [0.0; AUDIO_FRAME_SAMPLES];
        let now = speaker.first_packet;
        assert!(speaker.render(now, &mut output, 10));
        assert!(speaker.render(now + Duration::from_millis(10), &mut output, 10));
        assert_eq!(speaker.stats.quiet_skips, 1);
        assert_eq!(speaker.last_played, Some(2));
    }

    #[test]
    fn queued_redundancy_recovers_a_missing_packet_without_waiting_or_consuming_its_successor() {
        let origin = Instant::now();
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::Voip).unwrap();
        encoder.set_bitrate(opus::Bitrate::Bits(32000)).unwrap();
        encoder.set_inband_fec(true).unwrap();
        encoder.set_packet_loss_perc(10).unwrap();
        let mut packets = Vec::new();
        for seq in 0..30 {
            let pcm: Vec<_> = (0..960)
                .map(|i| (((seq * 960 + i) as f32) * 0.07).sin() * 0.2)
                .collect();
            packets.push(encoder.encode_vec_float(&pcm, 1500).unwrap());
        }
        let mut speaker = Speaker::new(origin).unwrap();
        let mut reference = Decoder::new(48000, Channels::Mono).unwrap();
        for index in 0..20 {
            let sent = if index == 18 { 19 } else { index };
            speaker.push_timed(
                sent as u64 + 1,
                sent as u64 * 960,
                sent == 0,
                packets[sent].clone(),
                origin,
            );
            let mut expected = [0.0; 960];
            reference
                .decode_float(
                    &packets[if index == 18 { 19 } else { index }],
                    &mut expected,
                    index == 18,
                )
                .unwrap();
            let mut output = [0.0; AUDIO_FRAME_SAMPLES];
            let at = origin + Duration::from_millis(index as u64 * 20);
            assert!(speaker.render(at, &mut output, 20));
            assert_eq!(output, expected, "packet {index}");
            if index == 18 {
                assert!(
                    speaker.packets.contains_key(&20),
                    "recovery consumed the next packet"
                );
                assert_eq!(speaker.next_deadline, Some(at + FRAME));
            }
        }
        // Rebuilt from redundancy, not guessed.
        assert_eq!((speaker.stats.concealed, speaker.stats.recovered), (0, 1));
    }

    fn fec_packets(count: usize, fec: bool) -> Vec<Vec<u8>> {
        let mut encoder = crate::audio_settings::make_voice_encoder_with_recovery(96, fec).unwrap();
        (0..count)
            .map(|seq| {
                let pcm: Vec<_> = (0..480)
                    .map(|i| (((seq * 480 + i) as f32) * 0.07).sin() * 0.2)
                    .collect();
                encoder.encode_vec_float(&pcm, 1500).unwrap()
            })
            .collect()
    }

    #[test]
    fn an_encoder_restart_that_continues_the_source_clock_keeps_playout_timing() {
        // Automatic loss recovery rebuilds the sender's encoder mid-sentence.
        // That restart is not a new talkspurt and must not re-prime the buffer.
        let origin = Instant::now();
        let plain = fec_packets(10, false);
        let protected = fec_packets(10, true);
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.configure_adaptation(true);
        let frame = Duration::from_millis(10);
        let mut output = [0.0; AUDIO_FRAME_SAMPLES];
        let mut gaps = 0;
        let mut started = false;
        for index in 0..20u64 {
            let bytes = if index < 10 {
                plain[index as usize].clone()
            } else {
                protected[index as usize - 10].clone()
            };
            let at = origin + frame * index as u32;
            speaker.push_timed(index + 1, index * 480, index == 0 || index == 10, bytes, at);
            if index == 10 {
                // The link just got worse: the learned target rises from 20 to 30 ms.
                speaker.adaptation.as_mut().unwrap().late_packet(at);
            }
            if speaker.render(at, &mut output, 10) {
                started = true;
            } else if started {
                gaps += 1;
            }
        }
        assert!(started);
        assert_eq!(gaps, 0, "silence inserted mid-sentence");
        assert_eq!(speaker.last_packet_played.unwrap().0, 18);
        // The higher target is reached with one concealed hold instead.
        assert_eq!((speaker.stats.concealed, speaker.stats.held), (0, 1));
    }

    #[test]
    fn redundancy_flag_reads_the_silk_header_of_real_opus_packets() {
        let with = fec_packets(20, true);
        let without = fec_packets(20, false);
        // The first packet has no earlier frame to protect.
        assert!(!carries_redundancy(&with[0]));
        assert!(with[2..].iter().all(|packet| carries_redundancy(packet)));
        assert!(without.iter().all(|packet| !carries_redundancy(packet)));
        assert!(!carries_redundancy(&[]));
        assert!(!carries_redundancy(&[with[5][0]]));
    }

    #[test]
    fn a_two_packet_burst_recovers_its_second_frame_from_redundancy() {
        let origin = Instant::now();
        let packets = fec_packets(30, true);
        let mut speaker = Speaker::new(origin).unwrap();
        let mut reference = Decoder::new(48_000, Channels::Mono).unwrap();
        let frame = Duration::from_millis(10);
        // Packets 11 and 12 are lost; 13 is queued when 11 is due. Three
        // packets wait ahead of playout, well inside the storage cap.
        let push = |speaker: &mut Speaker, index: usize| {
            if index != 10 && index != 11 {
                // No restart flag: a quiet first frame would be skipped as preroll.
                speaker.push_timed(
                    index as u64 + 1,
                    index as u64 * 480,
                    false,
                    packets[index].clone(),
                    origin,
                );
            }
        };
        for index in 0..3 {
            push(&mut speaker, index);
        }
        for index in 0..18usize {
            push(&mut speaker, index + 3);
            let mut expected = [0.0; 480];
            match index {
                10 => reference.decode_float(&[], &mut expected, false),
                11 => reference.decode_float(&packets[12], &mut expected, true),
                _ => reference.decode_float(&packets[index], &mut expected, false),
            }
            .unwrap();
            let mut output = [0.0; AUDIO_FRAME_SAMPLES];
            assert!(speaker.render(origin + frame * index as u32, &mut output, 20));
            assert_eq!(output[..480], expected, "frame {index}");
        }
        assert_eq!((speaker.stats.concealed, speaker.stats.recovered), (1, 1));
        assert_eq!(speaker.last_packet_played.unwrap().0, 18);
    }

    #[test]
    fn quiet_speech_survives_a_standing_backlog_without_shortening_words() {
        let origin = Instant::now();
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let mut speaker = Speaker::new(origin).unwrap();
        // Enough queued speech to activate standing-queue recovery. Its level
        // is below the old peak threshold, but must still be heard in full.
        for seq in 1..=200u64 {
            let pcm: Vec<_> = (0..480)
                .map(|i| (((seq - 1) * 480 + i) as f32 * 0.07).sin() * 0.003)
                .collect();
            let mut bytes = [0; 400];
            let n = encoder.encode_float(&pcm, &mut bytes).unwrap();
            let arrival = origin + Duration::from_millis((seq - 1) * 10);
            speaker.push_timed(seq, (seq - 1) * 480, seq == 1, bytes[..n].to_vec(), arrival);
            if seq >= 7 {
                let mut output = [0.0; AUDIO_FRAME_SAMPLES];
                assert!(speaker.render(arrival, &mut output, 10));
            }
        }
        assert_eq!(speaker.stats.quiet_skips, 0, "quiet speech was shortened");
        assert!(near_silence(&[0.00001; 480]));
        assert!(!near_silence(&[0.0005; 480]));
        assert!(!near_silence(&[f32::NAN; 480]));
    }

    #[test]
    fn a_long_mixer_stall_discards_the_tail_even_before_the_next_packet_is_very_late() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        speaker.push_timed(1, 0, true, packet(), now);
        speaker.push_timed(2, AUDIO_FRAME_SAMPLES as u64, false, packet(), now);
        let mut output = [0.0; 120];
        assert!(speaker.render_quantum(now, &mut output, 20));
        assert_eq!(speaker.pending_pcm.len(), AUDIO_FRAME_SAMPLES - 120);
        // The next 20 ms source packet is only 5 ms late, but the next
        // decoded mixer fraction is 22.5 ms late and must be discarded.
        assert!(speaker.render_quantum(now + Duration::from_millis(25), &mut output, 20));
        assert_eq!(speaker.last_played, Some(2));
        assert_eq!(speaker.pending_pcm.len(), AUDIO_FRAME_SAMPLES - 120);
        assert_eq!(speaker.stats.concealed, 0);
    }

    #[test]
    fn stable_ten_ms_path_starts_ten_ms_earlier_without_losing_audio() {
        let origin = Instant::now();
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let mut baseline = Speaker::new(origin).unwrap();
        let mut optimized = Speaker::new(origin).unwrap();
        optimized.configure_adaptation(true);
        let mut first_output = [None, None];
        let mut output_samples = [0usize; 2];
        let mut rendered_audio = [Vec::new(), Vec::new()];
        // 1,000 real Opus packets over a deterministic, stable 5 ms network.
        // Source and recipient clocks are explicit; no wall-clock sleeps or devices.
        for millis in 0..10_030u64 {
            let now = origin + Duration::from_millis(millis);
            if (15..=10_005).contains(&millis) && (millis - 15) % 10 == 0 {
                let sequence = (millis - 15) / 10 + 1;
                let pcm: Vec<_> = (0..480)
                    .map(|i| ((i as u64 + (sequence - 1) * 480) as f32 * 0.07).sin() * 0.2)
                    .collect();
                let mut bytes = [0; 400];
                let size = encoder.encode_float(&pcm, &mut bytes).unwrap();
                for speaker in [&mut baseline, &mut optimized] {
                    speaker.push_timed(
                        sequence,
                        (sequence - 1) * 480,
                        sequence == 1,
                        bytes[..size].to_vec(),
                        now,
                    );
                }
            }
            if millis % 5 == 0 {
                for (index, speaker) in [&mut baseline, &mut optimized].into_iter().enumerate() {
                    // Stop after the last real packet's tail; end-of-call silence
                    // is not packet loss and must not enter the comparison.
                    if output_samples[index] == 480_000 {
                        continue;
                    }
                    let mut output = [0.0; 240];
                    if speaker.render_quantum(now, &mut output, 20) {
                        first_output[index].get_or_insert(millis);
                        output_samples[index] += output.len();
                        assert!(output.iter().all(|sample| sample.is_finite()));
                        rendered_audio[index].extend_from_slice(&output);
                    }
                }
            }
        }
        assert_eq!(first_output, [Some(25), Some(25)]);
        assert_eq!(output_samples, [480_000, 480_000]);
        assert_eq!(rendered_audio[0], rendered_audio[1]);
        for speaker in [&baseline, &optimized] {
            assert_eq!(speaker.last_packet_played.unwrap().0, 1000);
            assert_eq!(speaker.stats.concealed, 0);
            assert_eq!(speaker.stats.late, 0);
            assert_eq!(speaker.stats.held, 0);
            assert_eq!(speaker.stats.quiet_skips, 0);
        }
        println!("Stable 10 ms Opus path: first playout 25 -> 15 ms; all 480000 samples retained; zero concealment. Excludes physical audio devices.");
    }

    #[test]
    fn two_point_five_ms_opus_keeps_exact_clock_over_ten_seconds() {
        let origin = Instant::now();
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.configure_adaptation(true);
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let mut encoded = [0; 400];
        let mut first = None;
        let mut rendered = 0;
        for tick in 0..4010_u64 {
            let now = origin + Duration::from_micros(tick * 2500);
            if tick < 4000 {
                let pcm: Vec<_> = (0..120)
                    .map(|i| ((tick * 120 + i) as f32 * 0.03).sin() * 0.2)
                    .collect();
                let size = encoder.encode_float(&pcm, &mut encoded).unwrap();
                assert_eq!(
                    opus::packet::get_nb_samples(&encoded[..size], 48_000).unwrap(),
                    120
                );
                speaker.push_timed(
                    tick + 1,
                    tick * 120,
                    tick == 0,
                    encoded[..size].to_vec(),
                    now,
                );
            }
            if rendered < 480_000 {
                let mut output = [0.; 120];
                if speaker.render_quantum(now, &mut output, 10) {
                    first.get_or_insert(tick);
                    rendered += output.len();
                    assert!(output.iter().all(|x| x.is_finite()));
                }
            }
        }
        assert_eq!(first, Some(7)); // Eight 2.5 ms packets provide the 20 ms priming target.
        assert_eq!(rendered, 480_000);
        assert_eq!(speaker.expected, Some((4001, 480_000)));
        assert_eq!(
            speaker.next_deadline,
            Some(origin + Duration::from_micros(4007 * 2500))
        );
        assert_eq!(speaker.stats.concealed, 0);
        assert_eq!(speaker.stats.late, 0);
    }

    #[test]
    fn adaptive_packet_quantization_never_shrinks_below_floor_or_holds_above_ceiling() {
        for samples in [120, 240, 480, 960] {
            let origin = Instant::now();
            let frame_us = (samples * 1_000_000 / 48_000) as u64;
            let mut speaker = Speaker::new(origin).unwrap();
            speaker.configure_adaptation(true);
            let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
            let mut bytes = [0; 400];
            let size = encoder
                .encode_float(&vec![0.0; samples], &mut bytes)
                .unwrap();
            for sequence in 1..=8 {
                speaker.push_timed(
                    sequence,
                    (sequence - 1) * samples as u64,
                    sequence == 1,
                    bytes[..size].to_vec(),
                    origin,
                );
            }
            let policy = speaker.adaptation.as_mut().unwrap();
            for second in 0..5 {
                let now = origin + Duration::from_secs(second);
                policy.late_packet(now);
                policy.late_packet(now);
            }
            let mut output = [0.; AUDIO_FRAME_SAMPLES];
            for index in 0..8 {
                speaker.render(
                    origin + Duration::from_micros(index * frame_us),
                    &mut output,
                    20,
                );
                assert!(speaker.actual_delay_us <= MAX_LATE_DELAY_MS * 1000);
            }
            // Silence can shorten a recovered buffer by whole packets only.
            speaker.adaptation = Some(AdaptiveDelay::default());
            for sequence in 9..=200 {
                let now = origin + Duration::from_micros((sequence - 1) * frame_us);
                speaker.push_timed(
                    sequence,
                    (sequence - 1) * samples as u64,
                    false,
                    bytes[..size].to_vec(),
                    now,
                );
                speaker.render(now, &mut output, 20);
                assert!(speaker.actual_delay_us >= crate::adaptive_audio::MIN_DELAY_MS * 1000);
                assert!(speaker.actual_delay_us <= MAX_LATE_DELAY_MS * 1000);
            }
        }
    }
    #[test]
    fn all_packet_durations_mix_in_two_point_five_ms_quanta_and_restart_without_stretching() {
        let now = Instant::now();
        let mut speakers: Vec<_> = [120, 240, 480, 960]
            .into_iter()
            .map(|samples| {
                let mut speaker = Speaker::new(now).unwrap();
                let mut encoder =
                    Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
                for sequence in 1..=4 {
                    let pcm: Vec<_> = (0..samples)
                        .map(|i| (i as f32 * 0.07).sin() * 0.2)
                        .collect();
                    let mut bytes = [0; 400];
                    let size = encoder.encode_float(&pcm, &mut bytes).unwrap();
                    speaker.push_timed(
                        sequence,
                        (sequence - 1) * samples as u64,
                        sequence == 1,
                        bytes[..size].to_vec(),
                        now,
                    );
                }
                (samples, speaker)
            })
            .collect();
        for (samples, speaker) in &mut speakers {
            for quantum in 0..(*samples / 120 * 4) {
                let mut output = [0.; 120];
                assert!(speaker.render_quantum(
                    now + Duration::from_micros(quantum as u64 * 2500),
                    &mut output,
                    5
                ));
                assert!(output.iter().all(|x| x.is_finite()));
                if quantum > 0 {
                    assert!(output.iter().any(|x| x.abs() > 0.01));
                }
            }
            assert!(speaker.pending_pcm.is_empty());
            assert_eq!(speaker.last_packet_played, Some((4, 3 * *samples as u64)));
            assert_eq!(speaker.stats.concealed, 0);
            let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
            let mut bytes = [0; 400];
            let size = encoder.encode_float(&[0.2; 240], &mut bytes).unwrap();
            let at = now + Duration::from_millis(100);
            speaker.push_timed(5, 4800, true, bytes[..size].to_vec(), at);
            assert!(speaker.render_quantum(at, &mut [0.; 240], 5));
            assert_eq!(speaker.frame_samples, 240);
            assert_eq!(speaker.expected, Some((6, 5040)));
            assert_eq!(speaker.next_deadline, Some(at + Duration::from_millis(5)));
        }
    }

    #[test]
    fn short_packet_loss_conceals_exactly_one_packet_and_reorder_keeps_source_clock() {
        for samples in [240, 480] {
            let now = Instant::now();
            let mut speaker = Speaker::new(now).unwrap();
            let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
            let mut encoded = [0; 400];
            let size = encoder
                .encode_float(&vec![0.2; samples], &mut encoded)
                .unwrap();
            let bytes = encoded[..size].to_vec();
            speaker.push_timed(1, 0, true, bytes.clone(), now);
            speaker.push_timed(4, 3 * samples as u64, false, bytes.clone(), now);
            speaker.push_timed(3, 2 * samples as u64, false, bytes, now);
            let mut output = [0.; AUDIO_FRAME_SAMPLES];
            for frame in 0..4 {
                assert!(speaker.render(
                    now + Duration::from_millis((frame * samples / 48) as u64),
                    &mut output,
                    5
                ));
            }
            assert_eq!(speaker.stats.concealed, 1);
            assert_eq!(speaker.stats.reordered, 1);
            assert_eq!(speaker.expected, Some((5, 4 * samples as u64)));
            assert!(output[samples..].iter().all(|x| *x == 0.));
            assert_eq!(speaker.last_packet_played, Some((4, 3 * samples as u64)));
        }
    }

    #[test]
    fn lost_duration_change_restart_still_recovers_from_the_next_opus_packet() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        speaker.push_timed(1, 0, true, packet(), now);
        let mut output = [0.; AUDIO_FRAME_SAMPLES];
        assert!(speaker.render(now, &mut output, 5));
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let mut bytes = [0; 400];
        // Source packet 2 (the new restart) was lost; packet 3 is still playable.
        let size = encoder.encode_float(&[0.2; 240], &mut bytes).unwrap();
        speaker.push_timed(
            3,
            1200,
            false,
            bytes[..size].to_vec(),
            now + Duration::from_millis(20),
        );
        assert!(speaker.render(now + Duration::from_millis(20), &mut output, 5));
        assert!(speaker.render(now + Duration::from_millis(25), &mut output, 5));
        assert_eq!(speaker.stats.concealed, 1);
        assert_eq!(speaker.last_packet_played, Some((3, 1200)));
        assert_eq!(speaker.expected, Some((4, 1440)));
    }

    #[test]
    fn short_packet_priming_counts_audio_duration_and_rejects_oversized_opus() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let mut encoded = [0; 800];
        let size = encoder.encode_float(&[0.2; 240], &mut encoded).unwrap();
        let bytes = encoded[..size].to_vec();
        speaker.push_timed(1, 0, true, bytes.clone(), now);
        assert_eq!(
            speaker.next_playout_deadline(now, 20),
            Some(now + Duration::from_millis(20))
        );
        for sequence in 2..=3 {
            speaker.push_timed(
                sequence,
                (sequence - 1) * 240,
                false,
                bytes.clone(),
                now + Duration::from_millis((sequence - 1) * 5),
            );
        }
        assert_eq!(
            speaker.next_playout_deadline(now + Duration::from_millis(10), 20),
            Some(now + Duration::from_millis(20))
        );
        let at = now + Duration::from_millis(15);
        speaker.push_timed(4, 720, false, bytes, at);
        assert_eq!(speaker.next_playout_deadline(at, 20), Some(at));
        let mut output = [0.; 240];
        assert!(speaker.render_quantum(at, &mut output, 20));
        let size = encoder.encode_float(&[0.2; 1920], &mut encoded).unwrap();
        speaker.push_timed(5, 960, false, encoded[..size].to_vec(), at);
        assert!(!speaker.packets.contains_key(&5));
        let size = encoder.encode_float(&[0.2; 960], &mut encoded).unwrap();
        let mut fresh = Speaker::new(now).unwrap();
        fresh.push_timed(1, 0, true, encoded[..size].to_vec(), now);
        assert!(fresh.render_quantum(now, &mut output, 20));
        assert_eq!(fresh.pending_pcm.len(), 720);
        let _ = fresh.render_quantum(now + Duration::from_millis(100), &mut output, 20);
        assert_eq!(
            fresh.stats.concealed, 1,
            "stalled output decodes a new interval instead of draining the old tail"
        );
    }

    #[test]
    fn minimum_target_plays_first_packet_immediately_without_capture_phase_wait() {
        let origin = Instant::now();
        let arrival = origin + Duration::from_millis(7);
        let mut speaker = Speaker::new(origin).unwrap();
        assert_eq!(speaker.next_playout_deadline(origin, 20), None);
        speaker.push_timed(1, 0, true, packet(), arrival);
        assert_eq!(speaker.next_playout_deadline(arrival, 20), Some(arrival));
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        assert!(speaker.render(arrival, &mut out, 20));
        assert_eq!(speaker.last_played, Some(1));
        assert_eq!(
            speaker.next_playout_deadline(arrival, 20),
            Some(arrival + FRAME)
        );
        assert!(!speaker.render(arrival, &mut out, 20));
        assert_eq!(speaker.stats.concealed, 0);
    }
    #[test]
    fn initial_deadline_starts_on_packet_count_or_target_timer_whichever_is_first() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        speaker.push_timed(1, 0, true, packet(), now);
        assert_eq!(
            speaker.next_playout_deadline(now + Duration::from_millis(9), 40),
            Some(now + Duration::from_millis(40))
        );
        assert!(!speaker.render(now + Duration::from_millis(19), &mut out, 40));
        let second = now + FRAME;
        speaker.push_timed(2, 960, false, packet(), second);
        assert_eq!(speaker.next_playout_deadline(second, 40), Some(second));
        assert!(speaker.render(second, &mut out, 40));
        assert_eq!(
            speaker.next_playout_deadline(second, 40),
            Some(second + FRAME)
        );
        let mut lone = Speaker::new(now).unwrap();
        lone.push_timed(1, 0, true, packet(), now);
        assert!(!lone.render(now + Duration::from_millis(39), &mut out, 40));
        assert!(lone.render(now + Duration::from_millis(40), &mut out, 40));
        assert_eq!(
            lone.next_playout_deadline(now + Duration::from_millis(40), 40),
            Some(now + Duration::from_millis(60))
        );
    }
    #[test]
    fn deadlines_include_bounded_loss_concealment_then_stop_when_source_is_idle() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        speaker.push_timed(1, 0, true, packet(), now);
        assert!(speaker.render(now, &mut out, 20));
        for missing in 1..=3 {
            let due = now + FRAME * missing;
            assert_eq!(speaker.next_playout_deadline(due, 20), Some(due));
            assert!(speaker.render(due, &mut out, 20));
            assert!(!speaker.render(due, &mut out, 20));
        }
        let idle = now + FRAME * 4;
        assert!(!speaker.render(idle, &mut out, 20));
        assert_eq!(speaker.stats.concealed, 3);
        assert_eq!(speaker.next_playout_deadline(idle, 20), None);
        let resume = idle + Duration::from_millis(7);
        speaker.push_timed(5, 48_000, true, packet(), resume);
        assert_eq!(speaker.next_playout_deadline(resume, 20), Some(resume));
        assert!(speaker.render(resume, &mut out, 20));
        assert_eq!(speaker.last_played, Some(5));
        assert_eq!(speaker.stats.concealed, 3);
    }
    #[test]
    fn stalled_playout_never_bursts_even_when_exactly_one_frame_late() {
        for late in [FRAME, Duration::from_millis(100)] {
            let now = Instant::now();
            let mut speaker = Speaker::new(now).unwrap();
            let mut out = [0.0; AUDIO_FRAME_SAMPLES];
            for sequence in 1..=6 {
                speaker.push_timed(sequence, (sequence - 1) * 960, false, packet(), now);
            }
            assert!(speaker.render(now, &mut out, 20));
            let stalled = now + FRAME + late;
            assert!(speaker.render(stalled, &mut out, 20));
            assert_eq!(
                speaker.next_playout_deadline(stalled, 20),
                Some(stalled + FRAME)
            );
            assert!(!speaker.render(stalled, &mut out, 20));
            assert!(!speaker.render(stalled + FRAME - Duration::from_millis(1), &mut out, 20));
            assert!(speaker.render(stalled + FRAME, &mut out, 20));
            assert_eq!(speaker.last_played, Some(3));
            assert_eq!(speaker.stats.concealed, 0);
        }
    }
    #[test]
    fn gated_restart_does_not_lose_real_packets_to_concealed_sequence_positions() {
        for concealed in [1, 3] {
            let now = Instant::now();
            let mut speaker = Speaker::new(now).unwrap();
            let mut out = [0.0; AUDIO_FRAME_SAMPLES];
            speaker.push_timed(1, 0, true, packet(), now);
            assert!(speaker.render(now, &mut out, 20));
            for missing in 1..=concealed {
                assert!(speaker.render(now + FRAME * missing, &mut out, 20));
            }
            let resume = now + Duration::from_millis(200);
            speaker.push_timed(2, 9600, true, packet(), resume);
            speaker.push_timed(3, 10560, false, packet(), resume);
            assert_eq!(speaker.next_playout_deadline(resume, 20), Some(resume));
            assert!(speaker.render(resume, &mut out, 20));
            assert_eq!(speaker.last_played, Some(2));
            assert!(speaker.render(resume + FRAME, &mut out, 20));
            assert_eq!(speaker.last_played, Some(3));
            assert_eq!(speaker.stats.late, 0);
            // The restart exception cannot revive a previously played real
            // packet or a timestamp from before the new talkspurt.
            speaker.push_timed(2, 9600, true, packet(), resume);
            speaker.push_timed(3, 0, true, packet(), resume);
            assert_eq!(speaker.stats.late, 2);
        }
    }
    #[test]
    fn reorder_loss_and_deadlines_preserve_source_duration() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        speaker.push_timed(1, 0, true, packet(), now);
        speaker.push_timed(4, 2880, false, packet(), now);
        speaker.push_timed(2, 960, false, packet(), now);
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        assert!(speaker.render(now, &mut out, 40));
        assert!(!speaker.render(now + Duration::from_millis(5), &mut out, 40));
        assert!(speaker.render(now + Duration::from_millis(20), &mut out, 40));
        assert!(speaker.render(now + Duration::from_millis(40), &mut out, 40));
        assert_eq!(speaker.stats.concealed, 1);
        assert!(
            speaker.packets.contains_key(&4),
            "future audio cannot replace a lost deadline"
        );
        assert!(speaker.render(now + Duration::from_millis(60), &mut out, 40));
        assert_eq!(speaker.stats.reordered, 1);
        speaker.push_timed(3, 1920, false, packet(), now);
        assert_eq!(speaker.stats.late, 1);
    }
    #[test]
    fn interleaved_transport_counters_do_not_change_per_speaker_clock() {
        let now = Instant::now();
        let mut a = Speaker::new(now).unwrap();
        let mut b = Speaker::new(now).unwrap();
        for speaker in [&mut a, &mut b] {
            speaker.push_timed(1, 0, true, packet(), now);
            speaker.push_timed(2, 960, false, packet(), now);
        }
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        for millis in [0, 20] {
            for speaker in [&mut a, &mut b] {
                assert!(speaker.render(now + Duration::from_millis(millis), &mut out, 40));
            }
        }
        assert_eq!(a.stats.concealed + b.stats.concealed, 0);
    }
    #[test]
    fn gated_resume_uses_restart_without_old_loss_or_unbounded_storage() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        speaker.push_timed(1, 0, true, packet(), now);
        assert!(speaker.render(now + FRAME, &mut out, 20));
        speaker.push_timed(2, 48_000, true, packet(), now + Duration::from_secs(1));
        assert!(speaker.render(now + Duration::from_secs(1), &mut out, 20));
        assert_eq!(speaker.stats.concealed, 0);
        for sequence in 3..50 {
            speaker.push_timed(sequence, sequence * 960, false, packet(), now);
        }
        assert_eq!(speaker.packets.len(), 8); // 160 ms cap for 20 ms packets.
    }

    #[test]
    fn adaptive_hold_preserves_a_late_packet_and_never_replays_real_audio() {
        let now = Instant::now();
        let frame = Duration::from_millis(10);
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let encoded = encoder.encode_vec_float(&[0.1; 480], 1500).unwrap();
        let mut speaker = Speaker::new(now).unwrap();
        speaker.configure_adaptation(true);
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        speaker.push_timed(1, 0, true, encoded.clone(), now);
        speaker.push_timed(2, 480, false, encoded.clone(), now);
        assert!(speaker.render(now, &mut out, 20));
        assert!(speaker.render(now + frame, &mut out, 20));
        speaker.push_timed(4, 1440, false, encoded.clone(), now + frame * 2);
        assert!(speaker.render(now + frame * 2, &mut out, 20));
        assert_eq!(speaker.last_played, Some(3)); // One real loss concealment.
        speaker.push_timed(
            3,
            960,
            false,
            encoded.clone(),
            now + frame * 2 + Duration::from_millis(1),
        );
        assert!(speaker.render(now + frame * 3, &mut out, 20));
        assert_eq!(speaker.last_packet_played.unwrap().0, 2);
        assert_eq!(speaker.expected.unwrap().0, 4); // Real packet 4 waits through one hold.
        speaker.push_timed(6, 2400, false, encoded.clone(), now + frame * 4);
        assert!(speaker.render(now + frame * 4, &mut out, 20));
        assert_eq!(speaker.stats.held, 1);
        assert_eq!(speaker.expected.unwrap().0, 5);
        assert_eq!(speaker.last_played, Some(4));
        assert_eq!(speaker.buffer_target_ms(20), 30);
        speaker.push_timed(
            5,
            1920,
            false,
            encoded.clone(),
            now + frame * 4 + Duration::from_millis(5),
        );
        assert!(speaker.render(now + frame * 5, &mut out, 20));
        assert_eq!(speaker.last_packet_played.unwrap().0, 5);
        assert!(!speaker.render(now + frame * 5, &mut out, 20));
        assert!(speaker.render(now + frame * 6, &mut out, 20));
        assert_eq!(speaker.last_packet_played.unwrap().0, 6);
        assert_eq!(speaker.stats.concealed, 1);
    }

    #[test]
    fn adaptive_reorder_trace_has_bounded_memory_and_live_recovery() {
        let origin = Instant::now();
        let encoded = packet();
        let mut encoder =
            Encoder::new(AUDIO_SAMPLE_RATE, Channels::Mono, Application::LowDelay).unwrap();
        let mut silent_bytes = [0; 400];
        let count = encoder
            .encode_float(&[0.0; AUDIO_FRAME_SAMPLES], &mut silent_bytes)
            .unwrap();
        let quiet = silent_bytes[..count].to_vec();
        let mut arrivals = (1..=2000u64)
            .map(|sequence| {
                let source_ms = (sequence - 1) * 20;
                let delay = if sequence < 300 && sequence % 3 == 0 {
                    55
                } else {
                    20
                };
                (source_ms + delay, sequence)
            })
            .collect::<Vec<_>>();
        arrivals.sort_unstable();
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.configure_adaptation(true);
        let mut next = 0;
        let mut max_target = 20;
        let mut last_real = 0;
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        for millis in 0..=40_100 {
            let now = origin + Duration::from_millis(millis);
            while next < arrivals.len() && arrivals[next].0 <= millis {
                let sequence = arrivals[next].1;
                speaker.push_timed(
                    sequence,
                    (sequence - 1) * 960,
                    sequence == 1,
                    if sequence < 300 {
                        encoded.clone()
                    } else {
                        quiet.clone()
                    },
                    now,
                );
                next += 1;
            }
            if millis % 2 == 0 {
                speaker.render(now, &mut out, 20);
                if let Some((played, _)) = speaker.last_packet_played {
                    assert!(played >= last_real);
                    last_real = played;
                }
                assert!(out.iter().all(|sample| sample.is_finite()));
            }
            let target = speaker.buffer_target_ms(20);
            assert!((5..=80).contains(&target));
            max_target = max_target.max(target);
            assert!(speaker.packets.len() <= MAX_PACKETS);
        }
        assert!(
            max_target >= 40,
            "arrival variation must change actual playout, not only a displayed setting"
        );
        assert_eq!(speaker.buffer_target_ms(20), 5);
        assert!(speaker.stats.reordered > 0 && speaker.stats.held > 0);
        assert!(speaker.stats.quiet_skips > 0);
        assert_eq!(last_real, 2000);
    }

    #[test]
    fn adaptive_stalled_worker_discards_backlog_and_waits_for_future_deadline() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        speaker.configure_adaptation(true);
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        speaker.push_timed(1, 0, true, packet(), now);
        assert!(speaker.render(now + Duration::from_millis(10), &mut out, 20));
        for seq in 2..=16u64 {
            speaker.push_timed(
                seq,
                (seq - 1) * 960,
                false,
                packet(),
                now + FRAME * (seq as u32 - 1),
            );
        }
        let resumed = now + Duration::from_millis(310);
        assert!(speaker.render(resumed, &mut out, 20));
        assert_eq!(speaker.last_packet_played.unwrap().0, 16);
        assert!(!speaker.render(resumed, &mut out, 20));
        assert_eq!(
            speaker.next_playout_deadline(resumed, 20),
            Some(resumed + FRAME)
        );
        assert!(speaker.packets.is_empty());
    }

    #[test]
    fn adaptive_talkspurt_and_manual_switch_preserve_source_positions() {
        let now = Instant::now();
        let mut speaker = Speaker::new(now).unwrap();
        speaker.configure_adaptation(true);
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        speaker.push_timed(1, 0, true, packet(), now);
        assert!(speaker.render(now + Duration::from_millis(10), &mut out, 20));
        speaker
            .adaptation
            .as_mut()
            .unwrap()
            .late_packet(now + FRAME);
        speaker
            .adaptation
            .as_mut()
            .unwrap()
            .late_packet(now + FRAME);
        let resumed = now + Duration::from_secs(1);
        speaker.push_timed(2, 48_000, true, packet(), resumed);
        // One +10 ms raise from the 20 ms startup target reaches 30 ms, so the new
        // talkspurt waits up to its 30 ms target before playing a lone packet.
        assert!(!speaker.render(resumed, &mut out, 20));
        assert!(speaker.render(resumed + Duration::from_millis(30), &mut out, 20));
        assert_eq!(speaker.last_packet_played, Some((2, 48_000)));
        speaker.configure_adaptation(false);
        assert_eq!(speaker.buffer_target_ms(120), 120);
        speaker.push_timed(2, 48_000, true, packet(), resumed + FRAME * 3);
        assert!(speaker.packets.is_empty()); // Already played, never duplicated.
    }

    /// 10 ms Opus frames of one talkspurt: 0.7 s voiced, 0.3 s pause, repeated.
    fn talker(frames: usize) -> (Vec<Vec<u8>>, Vec<bool>) {
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let mut encoded = [0; 400];
        (0..frames)
            .map(|index| {
                let voiced = index % 100 < 70;
                let pcm: Vec<f32> = (0..480)
                    .map(|i| {
                        if voiced {
                            ((index * 480 + i) as f32 * 0.05).sin() * 0.3
                        } else {
                            0.0
                        }
                    })
                    .collect();
                let size = encoder.encode_float(&pcm, &mut encoded).unwrap();
                (encoded[..size].to_vec(), voiced)
            })
            .unzip()
    }

    struct Played {
        speaker: Speaker,
        /// (sequence, send-to-playout delay in ms) for every real packet heard.
        heard: Vec<(u64, f64)>,
        /// Real packets decoded but left out of the output by a quiet skip.
        omitted: Vec<u64>,
        /// Counters when the final packet was heard, before the up to three
        /// concealed frames that follow a talker who stopped.
        stats: JitterStats,
    }

    /// Source frame `n` is sent at `(n - 1) * 10 ms`; `arrivals` holds
    /// (sequence, arrival µs). Output runs in 2.5 ms device quanta.
    fn play(frames: &[Vec<u8>], arrivals: &[(u64, u64)], jitter_ms: u32, adaptive: bool) -> Played {
        let origin = Instant::now();
        let mut arrivals = arrivals.to_vec();
        arrivals.sort_by_key(|&(sequence, at)| (at, sequence));
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.configure_adaptation(adaptive);
        let (mut heard, mut omitted) = (Vec::new(), Vec::new());
        let mut stats = JitterStats::default();
        let last = arrivals
            .iter()
            .map(|&(sequence, _)| sequence)
            .max()
            .unwrap();
        let mut next = 0;
        let end = arrivals.last().unwrap().1 + 200_000;
        for tick in (0..=end).step_by(2500) {
            while let Some(&(sequence, at)) = arrivals.get(next).filter(|(_, at)| *at <= tick) {
                let bytes = frames[sequence as usize - 1].clone();
                let timestamp = (sequence - 1) * 480;
                let at = origin + Duration::from_micros(at);
                speaker.push_timed(sequence, timestamp, sequence == 1, bytes, at);
                next += 1;
            }
            let before = (speaker.last_packet_played, speaker.stats.quiet_skips);
            let now = origin + Duration::from_micros(tick);
            speaker.render_quantum(now, &mut [0.0; 120], jitter_ms);
            if let Some((sequence, _)) = speaker
                .last_packet_played
                .filter(|_| speaker.last_packet_played != before.0)
            {
                assert!(
                    before.0.is_none_or(|(old, _)| sequence > old),
                    "replayed old audio"
                );
                if speaker.stats.quiet_skips > before.1 {
                    omitted.push(sequence - 1);
                }
                let sent = (sequence - 1) as f64 * 10.0;
                heard.push((sequence, tick as f64 / 1000.0 - sent));
                if sequence == last {
                    stats = speaker.stats;
                }
            }
        }
        Played {
            speaker,
            heard,
            omitted,
            stats,
        }
    }

    /// A connection that gets slower in the middle of a sentence. What arrives
    /// after its turn is played, not thrown away and replaced by a guess.
    #[test]
    fn speech_that_arrives_late_is_played_and_not_guessed() {
        let (frames, _) = talker(3000);
        let mut worst = 0;
        for later_ms in [25, 45, 70] {
            // Every 3 s, 300 ms into the voiced part, the route holds
            // everything back once and then sends it on at once.
            let mut previous = 0;
            let arrivals: Vec<(u64, u64)> = (1..=3000u64)
                .map(|sequence| {
                    let sent = (sequence - 1) * 10_000;
                    let held = if sequence % 300 == 30 { later_ms * 1000 } else { 0 };
                    previous = previous.max(sent + 20_000 + held);
                    (sequence, previous)
                })
                .collect();
            for automatic in [true, false] {
                let played = play(&frames, &arrivals, 10, automatic);
                let missed = arrivals.len() - played.heard.len() - played.omitted.len();
                println!("{later_ms} ms, automatic {automatic}: missed {missed} late {} concealed {} held {}", played.stats.late, played.stats.concealed, played.stats.held);
                worst = worst.max(missed);
            }
        }
        assert_eq!(worst, 0, "{worst} frames arrived and were never heard");
    }

    /// RELAY_VOICE_TRACE: lines of "timestamp_ms restart arrival_us", one per
    /// packet of 10 ms in the order sent.
    #[test]
    #[ignore = "plays a recorded trace of arrivals"]
    fn play_a_recorded_trace() {
        let path = std::env::var("RELAY_VOICE_TRACE").unwrap();
        let (frames, _) = talker(100);
        let origin = Instant::now();
        let mut arrivals: Vec<(u64, u64, bool, u64)> = std::fs::read_to_string(path).unwrap().lines()
            .enumerate()
            .filter_map(|(n, line)| {
                let mut parts = line.split_whitespace().map(|part| part.parse::<u64>().unwrap());
                let (timestamp, restart, at) = (parts.next()?, parts.next()?, parts.next()?);
                (at > 0).then_some((n as u64 + 1, timestamp * 48, restart == 1, at))
            }).collect();
        arrivals.sort_by_key(|packet| packet.3);
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.configure_adaptation(std::env::var_os("RELAY_VOICE_FIXED").is_none());
        let (mut next, mut targets, mut before) = (0, Vec::new(), JitterStats::default());
        let (mut delay, mut played) = (0u64, 0u64);
        let mut sent_at = std::collections::HashMap::new();
        let (mut received, mut second) = (0u64, 0u64);
        for tick in (0..=arrivals.last().unwrap().3 + 200_000).step_by(2500) {
            while let Some(&(sequence, timestamp, restart, at)) = arrivals.get(next).filter(|packet| packet.3 <= tick) {
                speaker.push_timed(sequence, timestamp, restart, frames[(sequence % 100) as usize].clone(), origin + Duration::from_micros(at));
                sent_at.insert(sequence, at);
                next += 1;
                received += 1;
            }
            let last = speaker.last_packet_played;
            speaker.render_quantum(origin + Duration::from_micros(tick), &mut [0.0; 120], 10);
            if let Some((sequence, _)) = speaker.last_packet_played.filter(|_| speaker.last_packet_played != last) {
                delay += tick - sent_at[&sequence];
                played += 1;
            }
            if tick / 5_000_000 > second {
                second = tick / 5_000_000;
                let now = speaker.stats;
                println!("{:>4} s: received {received} late {} concealed {} held {} target {} ms actual {} ms", second * 5,
                    now.late - before.late, now.concealed - before.concealed, now.held - before.held,
                    speaker.buffer_target_ms(10), speaker.actual_delay_us / 1000);
                targets.push(speaker.buffer_target_ms(10));
                (before, received) = (now, 0);
            }
        }
        let stats = speaker.stats;
        println!("PLAYED {played} mean wait {:.1} ms gaps {}", delay as f64 / played as f64 / 1000.0, stats.gaps);
        println!("TOTAL packets {} late {} ({:.1} %) concealed {} held {} quiet_skips {} mean target {}", arrivals.len(), stats.late,
            stats.late as f64 * 100.0 / arrivals.len() as f64, stats.concealed, stats.held, stats.quiet_skips,
            targets.iter().sum::<u32>() as usize / targets.len().max(1));
    }

    fn median_delay(played: &Played, sequences: std::ops::RangeInclusive<u64>) -> f64 {
        let mut delays: Vec<f64> = played
            .heard
            .iter()
            .filter(|(sequence, _)| sequences.contains(sequence))
            .map(|&(_, delay)| delay)
            .collect();
        delays.sort_by(f64::total_cmp);
        delays[delays.len() / 2]
    }

    fn target_after(played: &Played, jitter_ms: u32) -> f64 {
        let speaker = &played.speaker;
        f64::from(
            speaker
                .adaptation
                .as_ref()
                .map_or(jitter_ms, |p| p.target_ms()),
        )
    }

    #[test]
    fn faster_path_after_switch_drains_standing_queue_in_quiet_frames_only() {
        let (frames, voiced) = talker(800);
        // A 50 ms relayed path, then a 1 ms direct path from frame 201,
        // which is mid-word: the drain must wait for the next pause.
        let arrivals: Vec<_> = (1..=800u64)
            .map(|sequence| {
                let network = if sequence <= 200 { 50_000 } else { 1_000 };
                (sequence, (sequence - 1) * 10_000 + network)
            })
            .collect();
        for (jitter_ms, adaptive) in [(10, false), (40, false), (10, true)] {
            let played = play(&frames, &arrivals, jitter_ms, adaptive);
            let stats = played.stats;
            assert_eq!(
                (stats.late, stats.concealed),
                (0, 0),
                "{jitter_ms} {adaptive}"
            );
            assert!(stats.quiet_skips > 0);
            for sequence in &played.omitted {
                assert!(
                    !voiced[*sequence as usize - 1],
                    "speech frame {sequence} skipped"
                );
                assert!(
                    *sequence > 270,
                    "drained before the first pause: {sequence}"
                );
            }
            for (index, _) in voiced.iter().enumerate().filter(|(_, voiced)| **voiced) {
                let sequence = index as u64 + 1;
                assert!(played.heard.iter().any(|(heard, _)| *heard == sequence));
            }
            let relayed = median_delay(&played, 100..=200);
            let direct = median_delay(&played, 780..=800);
            let target = target_after(&played, jitter_ms);
            println!(
                "Relay 50 ms -> direct 1 ms, {jitter_ms} ms adaptive={adaptive}: send-to-playout {relayed} -> {direct} ms, {} quiet frames left out. Virtual clock, excludes devices.",
                played.omitted.len()
            );
            assert!(relayed >= 50.0, "{relayed}");
            assert!(
                direct <= 1.0 + target + 5.0,
                "{jitter_ms} ms adaptive={adaptive}: {relayed} ms -> {direct} ms, target {target}"
            );
        }
    }

    #[test]
    fn standing_queue_after_overload_drains_back_to_target() {
        let (frames, voiced) = talker(1000);
        // From 2 s to 5 s each 10 ms packet needs 20 ms of uplink time and the
        // router drops packets that would wait over 250 ms. Afterwards its queue
        // empties at 0.5 ms per packet, so the backlog arrives as one burst.
        let mut link_free = 0;
        let mut arrivals = Vec::new();
        for sequence in 1..=1000u64 {
            let sent = (sequence - 1) * 10_000;
            let start = sent.max(link_free);
            if start - sent > 250_000 {
                continue;
            }
            link_free = start
                + if (201..=500).contains(&sequence) {
                    20_000
                } else {
                    500
                };
            arrivals.push((sequence, link_free + 20_000));
        }
        for (jitter_ms, adaptive) in [(10, false), (40, false), (10, true)] {
            let played = play(&frames, &arrivals, jitter_ms, adaptive);
            for sequence in &played.omitted {
                assert!(
                    !voiced[*sequence as usize - 1],
                    "speech frame {sequence} skipped"
                );
            }
            for (index, _) in voiced.iter().enumerate().skip(700).filter(|(_, v)| **v) {
                let sequence = index as u64 + 1;
                assert!(played.heard.iter().any(|(heard, _)| *heard == sequence));
            }
            let settled = median_delay(&played, 900..=1000);
            let target = target_after(&played, jitter_ms);
            println!(
                "Overload 2-5 s, {jitter_ms} ms adaptive={adaptive}: send-to-playout settles at {settled} ms (network 20.5 ms), {} quiet frames left out. Virtual clock, excludes devices.",
                played.omitted.len()
            );
            assert!(
                settled <= 20.5 + target + 5.0,
                "{jitter_ms} ms adaptive={adaptive}: settled at {settled} ms, target {target}"
            );
        }
    }

    #[test]
    fn permanent_loss_does_not_inflate_automatic_delay_beyond_arrival_jitter() {
        let (frames, _) = talker(1200);
        let trace = |loss: bool| {
            (1..=1200u64)
                .filter(|sequence| !loss || sequence % 37 != 0)
                .map(|sequence| {
                    (
                        sequence,
                        (sequence - 1) * 10_000
                            + 35_000
                            + [0, 18_000, 3_000, 22_000, 1_000, 10_000][sequence as usize % 6],
                    )
                })
                .collect::<Vec<_>>()
        };
        let jitter = play(&frames, &trace(false), 10, true);
        let lossy = play(&frames, &trace(true), 10, true);
        let jitter_delay = median_delay(&jitter, 900..=1200);
        let loss_delay = median_delay(&lossy, 900..=1200);
        println!("Identical uneven arrivals, adding 1/37 loss: automatic send-to-playout {jitter_delay} -> {loss_delay} ms; target {} -> {} ms", target_after(&jitter, 10), target_after(&lossy, 10));
        assert!(target_after(&lossy, 10) <= target_after(&jitter, 10) + 10.0);
        assert!(
            loss_delay <= jitter_delay + 10.0,
            "unrecoverable loss added wait: {jitter_delay} -> {loss_delay}"
        );
        assert!(
            lossy.stats.late <= jitter.stats.late + 2,
            "late packets regressed"
        );
        assert!(
            lossy.stats.concealed <= jitter.stats.concealed + 34,
            "concealment beyond actual dropped packets"
        );
    }

    /// Nothing comes after the last word, and that is no gap in what is said.
    #[test]
    fn the_end_of_a_sentence_is_not_counted_as_a_gap() {
        let (frames, _) = talker(100);
        let origin = Instant::now();
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.configure_adaptation(true);
        let mut gaps = 0;
        let (mut sequence, mut lost) = (0u64, 0);
        for tick in 0..4000u64 {
            let now = origin + Duration::from_micros(tick * 2500);
            // Ten sentences of 0.6 s, one a second. The fifth loses a packet.
            let at = tick * 5 / 2;
            if tick % 4 == 0 && at % 1000 < 600 {
                sequence += 1;
                if at == 4300 {
                    lost += 1;
                } else {
                    speaker.push_timed(sequence, at * 48, at % 1000 == 0, frames[(at / 10 % 100) as usize].clone(), now);
                }
            }
            speaker.render_quantum(now, &mut [0.0; 120], 10);
            gaps += std::mem::take(&mut speaker.stats.gaps);
        }
        assert_eq!((gaps, lost), (1, 1));
        assert!(speaker.stats.concealed >= 20, "{:?}", speaker.stats.concealed);
    }

    #[test]
    #[ignore = "virtual network timing comparison; generated Opus only, no devices or WAN"]
    fn report_real_opus_playout_under_uneven_arrival_and_loss() {
        let (frames, voiced) = talker(1200);
        for (trace, uneven, loss) in [
            ("steady", false, false),
            ("uneven", true, false),
            ("uneven-loss", true, true),
        ] {
            let arrivals: Vec<_> = (1..=1200u64)
                .filter(|sequence| !loss || sequence % 37 != 0)
                .map(|sequence| {
                    let variation = if uneven {
                        [0, 18_000, 3_000, 22_000, 1_000, 10_000][sequence as usize % 6]
                    } else {
                        0
                    };
                    (sequence, (sequence - 1) * 10_000 + 35_000 + variation)
                })
                .collect();
            let sent_voiced = arrivals
                .iter()
                .filter(|(sequence, _)| voiced[*sequence as usize - 1])
                .count();
            for (mode, target, automatic) in [
                ("fixed10", 10, false),
                ("fixed40", 40, false),
                ("automatic", 10, true),
            ] {
                let played = play(&frames, &arrivals, target, automatic);
                let heard_voiced = played
                    .heard
                    .iter()
                    .filter(|(sequence, _)| {
                        voiced[*sequence as usize - 1] && !played.omitted.contains(sequence)
                    })
                    .count();
                let stats = played.speaker.stats;
                let median = median_delay(&played, 900..=1200);
                println!("trace={trace} mode={mode} sent_voiced={sent_voiced} decoded_voiced={heard_voiced} late={} concealed={} held={} median_send_to_play_ms={median:.2} final_target_ms={}",
                    stats.late, stats.concealed, stats.held, played.speaker.buffer_target_ms(target));
                assert!(played.heard.len() <= arrivals.len());
                if !uneven {
                    assert_eq!(
                        heard_voiced, sent_voiced,
                        "steady delivery must preserve speech"
                    );
                }
            }
        }
    }
    #[test]
    fn every_profile_renders_all_samples_and_reports_concealment() {
        use super::network_profiles::{simulate, PROFILES};
        for profile in &PROFILES {
            let report = simulate(profile, 1000);
            println!("{}: {report:?}", profile.name);
            assert!(
                report.rendered_samples + report.trimmed_silence_samples >= 1000 * 480,
                "{}: lost rendered audio {report:?}",
                profile.name
            );
            assert_eq!(report.silent_gaps, 0, "{}: {report:?}", profile.name);
            if profile.loss_pct > 0.0 {
                assert!(report.lost > 0, "{}: no network loss drawn", profile.name);
                assert!(report.concealed > 0, "{}: {report:?}", profile.name);
            } else {
                assert_eq!(report.concealed, 0, "{}: {report:?}", profile.name);
            }
        }
        let lan = simulate(&PROFILES[0], 1000);
        assert_eq!(PROFILES[0].name, "lan_wired");
        assert_eq!(lan.first_playout_ms, Some(25));
        assert_eq!((lan.late, lan.held), (0, 0));
        assert_eq!(lan.trimmed_silence_samples, 240, "only 5 ms of silence removed");
        assert_eq!(lan.rendered_samples + lan.trimmed_silence_samples, 480_000);
        // A fixed seed: the same profile always produces the same report.
        assert_eq!(simulate(&PROFILES[2], 1000), simulate(&PROFILES[2], 1000));
    }

    #[test]
    fn automatic_loss_recovery_rebuilds_lost_speech_without_touching_a_clean_lan() {
        use super::network_profiles::{simulate_with, PROFILES};
        use crate::audio_settings::LossRecovery;
        for profile in &PROFILES {
            let off = simulate_with(profile, 1000, LossRecovery::Off);
            let automatic = simulate_with(profile, 1000, LossRecovery::Automatic);
            println!(
                "{}: off {off:?}\n{}: automatic {automatic:?}",
                profile.name, profile.name
            );
            assert!(
                automatic.rendered_samples + automatic.trimmed_silence_samples >= 480_000,
                "{}: {automatic:?}",
                profile.name
            );
            assert_eq!(automatic.silent_gaps, 0, "{}: {automatic:?}", profile.name);
            assert!(automatic.concealed <= off.concealed, "{}", profile.name);
            if profile.name == "lan_wired" {
                assert_eq!(automatic, off, "a clean network never switches recovery on");
                assert_eq!(automatic.first_playout_ms, Some(25));
                assert_eq!(automatic.recovery_on_ms, None);
            }
            if profile.name == "wifi_busy" {
                // Measured 74 -> 66 with 8 rebuilt. Opus redundancy covers one
                // frame, so the first frame of each two-packet burst and the
                // packets that arrive late stay concealed: see
                // docs/network-profiles-20261028.md. It switches on once a
                // second of packets (100) shows the loss.
                assert!(automatic.recovery_on_ms.is_some_and(|at| at <= 1100));
                assert!(automatic.recovered > 0, "{automatic:?}");
                assert!(automatic.concealed < off.concealed, "{automatic:?}");
                assert!(
                    automatic.final_delay_ms <= off.final_delay_ms,
                    "recovery added buffering"
                );
            }
        }
    }

    #[test]
    fn copies_cut_busy_wifi_concealment_without_more_delay_or_double_bandwidth() {
        use super::network_profiles::{run, Redundancy, Sender, PROFILES};
        for packet_ms in [10u32, 20] {
            let sender = |redundancy| Sender {
                redundancy,
                ..Sender::new(packet_ms as usize * 48, 64)
            };
            for profile in &PROFILES {
                let shipped = run(profile, 10.0, sender(Redundancy::Off));
                let copies = run(
                    profile,
                    10.0,
                    sender(Redundancy::Automatic(super::redundancy::PLAN)),
                );
                println!(
                    "{0}: shipped {shipped:?}\n{0}: copies {copies:?}",
                    profile.name
                );
                assert!(
                    copies.rendered_samples + copies.trimmed_silence_samples >= 480_000,
                    "{}: {copies:?}",
                    profile.name
                );
                // wifi_good with 20 ms packets has one gap with or without copies.
                assert!(
                    copies.silent_gaps <= shipped.silent_gaps,
                    "{}: {copies:?}",
                    profile.name
                );
                assert!(copies.concealed <= shipped.concealed, "{}", profile.name);
                assert!(
                    copies.final_delay_ms <= shipped.final_delay_ms,
                    "{}",
                    profile.name
                );
                assert_eq!(
                    copies.first_playout_ms, shipped.first_playout_ms,
                    "{}",
                    profile.name
                );
                // While on: frame, copy and framing within twice the setting and
                // within twice what the shipped sender put on the same link.
                assert!(
                    copies.payload_on_bytes * 8 <= 2 * 64 * copies.on_ms,
                    "{}",
                    profile.name
                );
                assert!(
                    copies.payload_on_bytes * 10_000 <= 2 * shipped.payload_bytes * copies.on_ms,
                    "{}: {} kbit/s while on",
                    profile.name,
                    copies.payload_on_bytes as f32 * 8.0 / copies.on_ms.max(1) as f32
                );
                match profile.name {
                    // Pairs of lost packets switch copies on once 100 packets show them.
                    "wifi_busy" => {
                        assert!(copies
                            .redundancy_on_ms
                            .is_some_and(|at| at <= 110 * u64::from(packet_ms)));
                        assert!(copies.copied > 0 && copies.concealed < shipped.concealed);
                    }
                    // Single losses (FEC's job) and clean links never send copies.
                    _ => {
                        assert_eq!(copies.redundancy_on_ms, None, "{}", profile.name);
                        assert_eq!(copies, shipped, "{}", profile.name);
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "prints the tables of docs/audio-loss-redundancy-20261030.md"]
    fn report_loss_redundancy_tables() {
        use super::network_profiles::{run, Redundancy, Sender, PROFILES};
        use super::redundancy::Plan;
        use crate::audio_settings::LossRecovery;
        let plan = |distances: &'static [u8], keep_fec: bool, budget: f32| Plan {
            distances,
            keep_fec,
            budget,
        };
        let selection = std::env::var("RELAY_RED_MODES").unwrap_or_default();
        // (label, recovery, redundancy, fixed receive buffer)
        type Mode = (&'static str, LossRecovery, Redundancy, Option<u32>);
        let automatic = LossRecovery::Automatic;
        let modes: Vec<Mode> = match selection.as_str() {
            "shipped" => vec![("shipped", automatic, Redundancy::Off, None)],
            // Whether the lower segSNR with FEC is the codec mode or alignment.
            "check" => vec![
                ("FEC off", LossRecovery::Off, Redundancy::Off, None),
                ("FEC always", LossRecovery::Always, Redundancy::Off, None),
            ],
            // What one more packet of receive buffering would buy.
            "buffer" => [30, 40]
                .into_iter()
                .flat_map(|ms| {
                    [
                        ("shipped", automatic, Redundancy::Off, Some(ms)),
                        (
                            "d1 2x",
                            automatic,
                            Redundancy::Automatic(plan(&[1], false, 2.0)),
                            Some(ms),
                        ),
                        (
                            "d1,2 2x",
                            automatic,
                            Redundancy::Automatic(plan(&[1, 2], false, 2.0)),
                            Some(ms),
                        ),
                    ]
                })
                .collect(),
            _ => vec![
                ("shipped", automatic, Redundancy::Off, None),
                (
                    "copies (ships)",
                    automatic,
                    Redundancy::Automatic(super::redundancy::PLAN),
                    None,
                ),
                (
                    "d1 1.75x",
                    automatic,
                    Redundancy::Automatic(plan(&[1], false, 1.75)),
                    None,
                ),
                (
                    "d1 2x",
                    automatic,
                    Redundancy::Automatic(plan(&[1], false, 2.0)),
                    None,
                ),
                (
                    "d1+fec 2x",
                    automatic,
                    Redundancy::Automatic(plan(&[1], true, 2.0)),
                    None,
                ),
                (
                    "d1 1x",
                    automatic,
                    Redundancy::Automatic(plan(&[1], false, 1.0)),
                    None,
                ),
                (
                    "d1,2 2x",
                    automatic,
                    Redundancy::Automatic(plan(&[1, 2], false, 2.0)),
                    None,
                ),
            ],
        };
        println!("| profile | packet | kbit/s | mode | lost | concealed | rebuilt (FEC) | copied | late | held | first sound | buffer at end | LSD (dB) | segSNR (dB) | payload kbit/s | while on | copies on |");
        println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
        let only = match selection.as_str() {
            "check" => Some("lan_wired"),
            "buffer" => Some("wifi_busy"),
            _ => None,
        };
        let narrow = only.is_some();
        for packet_ms in if narrow { vec![10u32] } else { vec![10, 20] } {
            for bitrate_kbps in if narrow { vec![64] } else { vec![32, 48, 64] } {
                for profile in PROFILES
                    .iter()
                    .filter(|p| only.is_none_or(|name| p.name == name))
                {
                    for &(label, recovery, redundancy, fixed_buffer_ms) in &modes {
                        let report = run(
                            profile,
                            10.0,
                            Sender {
                                recovery,
                                redundancy,
                                fixed_buffer_ms,
                                ..Sender::new(packet_ms as usize * 48, bitrate_kbps)
                            },
                        );
                        let label = fixed_buffer_ms
                            .map_or(label.to_string(), |ms| format!("{label}, {ms} ms buffer"));
                        println!(
                            "| `{}` | {packet_ms} ms | {bitrate_kbps} | {label} | {} | {} | {} | {} | {} | {} | {} ms | {} ms | {:.2} | {:.2} | {:.1} | {} | {} |",
                            profile.name,
                            report.lost,
                            report.concealed,
                            report.recovered,
                            report.copied,
                            report.late,
                            report.held,
                            report.first_playout_ms.unwrap_or(0),
                            report.final_delay_ms,
                            report.lsd_centi_db as f32 / 100.0,
                            report.segsnr_centi_db as f32 / 100.0,
                            report.payload_bytes as f32 * 8.0 / 10.0 / 1000.0,
                            if report.on_ms == 0 {
                                "—".to_string()
                            } else {
                                format!("{:.1}", report.payload_on_bytes as f32 * 8.0 / report.on_ms as f32)
                            },
                            report
                                .redundancy_on_ms
                                .map_or(
                                    if report.on_ms > 0 { "always" } else { "never" }.to_string(),
                                    |at| format!("{:.2} s", at as f32 / 1000.0),
                                ),
                        );
                    }
                }
            }
        }
    }

    /// The networks of docs/audio-short-packet-recovery-20261214.md.
    fn short_packet_scenarios() -> Vec<super::network_profiles::NetworkProfile> {
        use super::network_profiles::NetworkProfile;
        let net = |name, jitter_ms, loss_pct, reorder_pct, burst_len| NetworkProfile {
            name,
            one_way_ms: 10,
            jitter_ms,
            loss_pct,
            reorder_pct,
            burst_len,
        };
        vec![
            net("stable", 0, 0.0, 0.0, 1),
            net("jitter_20", 20, 0.0, 0.0, 1),
            net("reorder_5", 2, 0.0, 5.0, 1),
            net("loss_1", 2, 1.0, 0.0, 1),
            net("loss_3", 2, 3.0, 0.0, 1),
            net("loss_5", 2, 5.0, 0.0, 1),
            net("burst_3x3", 2, 3.0, 0.0, 3),
        ]
    }

    fn clean_return() -> super::network_profiles::NetworkProfile {
        super::network_profiles::NetworkProfile {
            name: "clean_return",
            one_way_ms: 10,
            jitter_ms: 2,
            loss_pct: 0.0,
            reorder_pct: 0.0,
            burst_len: 1,
        }
    }

    #[test]
    fn short_packets_recover_measured_loss_with_copies_without_more_delay() {
        use super::network_profiles::{run, Redundancy, Sender};
        use crate::audio_settings::LossRecovery;
        let plan = super::redundancy::SHORT_PLAN;
        for samples in [120usize, 240] {
            for profile in short_packet_scenarios() {
                let today = run(&profile, 10.0, Sender::new(samples, 128));
                let copies = run(
                    &profile,
                    10.0,
                    Sender {
                        redundancy: Redundancy::Automatic(plan),
                        ..Sender::new(samples, 128)
                    },
                );
                let off = run(
                    &profile,
                    10.0,
                    Sender {
                        recovery: LossRecovery::Off,
                        redundancy: Redundancy::Automatic(plan),
                        ..Sender::new(samples, 128)
                    },
                );
                println!("{} {samples}: today {today:?}\ncopies {copies:?}", profile.name);
                // Off is Off: exactly today's packets.
                assert_eq!(off, today, "{} {samples}", profile.name);
                assert_eq!(off.copy_packets, 0);
                assert!(copies.rendered_samples + copies.trimmed_silence_samples >= today.rendered_samples + today.trimmed_silence_samples, "{}", profile.name);
                assert!(copies.silent_gaps <= today.silent_gaps, "{}", profile.name);
                assert_eq!(copies.first_playout_ms, today.first_playout_ms, "{}", profile.name);
                // 2.5 ms: the copies arrive within the 10 ms buffer. 5 ms: a
                // copy one packet behind arrives at its frame's deadline, so
                // late copies raise the automatic buffer one step (10 ms).
                let allowed = if samples == 120 { 0.5 } else { 10.5 };
                assert!(
                    copies.mean_buffer_ms() <= today.mean_buffer_ms() + allowed,
                    "{} {samples}: copies added buffering",
                    profile.name
                );
                if profile.loss_pct <= 1.0 {
                    // Clean links and 1 % loss keep today's short packets.
                    assert_eq!(copies.redundancy_on_ms, None, "{} {samples}", profile.name);
                    assert_eq!(copies, today, "{} {samples}", profile.name);
                } else {
                    assert!(copies.redundancy_on_ms.is_some(), "{} {samples}", profile.name);
                    assert!(copies.copied > 0, "{} {samples}", profile.name);
                    assert!(
                        copies.concealed_us * 2 <= today.concealed_us,
                        "{} {samples}: concealed {} -> {} µs",
                        profile.name,
                        today.concealed_us,
                        copies.concealed_us
                    );
                    // Within twice the user's setting while copies are on.
                    assert!(
                        copies.payload_on_bytes * 8 * 1000 <= 2 * 128 * copies.on_us,
                        "{} {samples}",
                        profile.name
                    );
                }
            }
        }
    }

    #[test]
    fn stable_speech_buffer_reaches_five_ms_for_every_opus_packet_size() {
        for samples in [120usize, 240, 480, 960] {
            let origin = Instant::now();
            let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
            let bytes = encoder.encode_vec_float(&vec![0.0; samples], 1500).unwrap();
            let mut speaker = Speaker::new(origin).unwrap();
            speaker.configure_adaptation(true);
            assert_eq!(speaker.buffer_target_ms(10), 20);
            let mut out = [0.0; 120];
            let mut seq = 0u64;
            for tick in 0..2800u64 {
                let now = origin + Duration::from_micros(tick * 2500);
                if tick * 120 % samples as u64 == 0 {
                    seq += 1;
                    speaker.push_timed(seq, tick * 120, seq == 1, bytes.clone(), now);
                }
                speaker.render_quantum(now, &mut out, 10);
            }
            assert_eq!(speaker.buffer_target_ms(10), 5, "{samples} samples");
            assert_eq!(speaker.stats.late, 0);
            assert_eq!(speaker.stats.concealed, 0);
            let next = origin + Duration::from_secs(8);
            speaker.push_timed(seq + 5, 8 * 48_000, true, bytes, next);
            assert!(!speaker.render_quantum(next, &mut out, 10));
            assert!(speaker.render_quantum(next + Duration::from_millis(5), &mut out, 10));
            assert_eq!(speaker.buffer_target_ms(10), 5);
        }
    }

    #[test]
    fn one_speakers_uneven_link_never_delays_another_speaker() {
        let origin = Instant::now();
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let frames: Vec<Vec<u8>> = (0..800)
            .map(|_| encoder.encode_vec_float(&[0.1; 120], 1500).unwrap())
            .collect();
        let (mut steady, mut uneven) = (Speaker::new(origin).unwrap(), Speaker::new(origin).unwrap());
        steady.configure_adaptation(true);
        uneven.configure_adaptation(true);
        // Arrival in µs: 10 ms on the way; every 20th packet of the uneven
        // speaker is held up 30 ms.
        let arrival = |sequence: u64, uneven: bool| {
            sequence * 2_500 + 10_000 + if uneven && sequence % 20 == 0 { 30_000 } else { 0 }
        };
        let mut queue: Vec<(u64, u64, bool)> = (1..=frames.len() as u64)
            .flat_map(|sequence| [(arrival(sequence, false), sequence, false), (arrival(sequence, true), sequence, true)])
            .collect();
        queue.sort_unstable();
        let mut next = 0;
        let mut output = [0.0; 120];
        let mut highest_uneven = 20;
        for tick in (0..2_200_000u64).step_by(500) {
            while queue.get(next).is_some_and(|&(at, ..)| at <= tick) {
                let (at, sequence, is_uneven) = queue[next];
                let speaker = if is_uneven { &mut uneven } else { &mut steady };
                speaker.push_timed(
                    sequence,
                    (sequence - 1) * 120,
                    sequence == 1,
                    frames[sequence as usize - 1].clone(),
                    origin + Duration::from_micros(at),
                );
                next += 1;
            }
            if tick % 2_500 == 0 {
                let now = origin + Duration::from_micros(tick);
                steady.render_quantum(now, &mut output, 10);
                uneven.render_quantum(now, &mut output, 10);
                highest_uneven = highest_uneven.max(uneven.adaptation.as_ref().unwrap().target_ms());
                assert_eq!(
                    steady.adaptation.as_ref().unwrap().target_ms(),
                    20,
                    "the steady speaker keeps the 20 ms startup target"
                );
            }
        }
        assert!(highest_uneven > 20, "the uneven speaker gets more room");
        assert_eq!(steady.stats.late, 0);
    }

    #[test]
    fn a_listener_report_turns_recovery_on_for_loss_on_our_upload_only() {
        use super::network_profiles::{run, Redundancy, Sender};
        let profile = short_packet_scenarios()
            .into_iter()
            .find(|p| p.name == "loss_3")
            .unwrap();
        let sender = Sender {
            redundancy: Redundancy::Automatic(super::redundancy::SHORT_PLAN),
            reverse: Some(clean_return()),
            ..Sender::new(120, 128)
        };
        let blind = run(&profile, 10.0, sender);
        let told = run(&profile, 10.0, Sender { feedback: true, ..sender });
        println!("one-sided: blind {blind:?}\ntold {told:?}");
        assert_eq!(blind.redundancy_on_ms, None, "a clean return path shows nothing");
        assert!(told.redundancy_on_ms.is_some_and(|at| at <= 2_000), "{told:?}");
        assert!(told.concealed_us * 2 <= blind.concealed_us, "{told:?}");
        // 10 ms packets: the report switches FEC on the same way.
        let ten = Sender {
            redundancy: Redundancy::Automatic(super::redundancy::PLAN),
            reverse: Some(clean_return()),
            ..Sender::new(480, 128)
        };
        assert_eq!(run(&profile, 10.0, ten).recovery_on_ms, None);
        assert!(run(&profile, 10.0, Sender { feedback: true, ..ten })
            .recovery_on_ms
            .is_some());
    }

    #[test]
    #[ignore = "prints the tables of docs/audio-short-packet-recovery-20261214.md"]
    fn report_short_packet_recovery_tables() {
        use super::network_profiles::{run, Redundancy, ReceiveReport, Sender};
        use super::redundancy::Plan;

        let plan = |distances: &'static [u8], budget: f32| Plan {
            distances,
            keep_fec: false,
            budget,
        };
        let bitrate = 128;
        let row = |scenario: &str, samples: usize, label: &str, r: &ReceiveReport| {
            let seconds = 10.0;
            let payload = r.payload_bytes as f32 * 8.0 / seconds / 1000.0;
            // IPv4 and UDP (28 bytes), Relay's UDP header (16), the audio
            // header (26) and one authentication tag (16): a lower bound.
            let wire = payload + r.packets_sent as f32 * 86.0 * 8.0 / seconds / 1000.0;
            println!(
                "| `{scenario}` | {} ms | {label} | {} | {} | {:.1} | {} | {} | {} | {} | {:.1} | {:.1} | {} | {:.2} | {:.0} | {:.0} | {} |",
                samples as f32 / 48.0,
                r.lost,
                r.concealed,
                r.concealed_us as f32 / 1000.0,
                r.dropouts,
                r.recovered,
                r.copied,
                r.late,
                r.mean_buffer_ms(),
                r.mean_send_ms(),
                r.first_playout_ms.unwrap_or(0),
                r.lsd_centi_db as f32 / 100.0,
                payload,
                wire,
                r.redundancy_on_ms
                    .or(r.recovery_on_ms)
                    .map_or("never".to_string(), |at| format!("{:.2} s", at as f32 / 1000.0)),
            );
        };
        println!("| network | packet | sender | lost packets | concealed frames | concealed ms | dropouts | rebuilt by FEC | played from copies | late | mean buffer ms | packet + codec ms | first sound ms | LSD dB | payload kbit/s | wire kbit/s (min) | recovery on at |");
        println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
        let modes: Vec<(&str, Sender)> = vec![
            ("today (nothing below 10 ms)", Sender::new(0, bitrate)),
            ("copies d1, 1.5x", Sender { redundancy: Redundancy::Automatic(plan(&[1], 1.5)), ..Sender::new(0, bitrate) }),
            ("copies d1+d2, 1.5x (ships)", Sender { redundancy: Redundancy::Automatic(super::redundancy::SHORT_PLAN), ..Sender::new(0, bitrate) }),
            ("copies d1+d2, 2x", Sender { redundancy: Redundancy::Automatic(plan(&[1, 2], 2.0)), ..Sender::new(0, bitrate) }),
            ("switch to 10 ms + FEC", Sender { switch_to_10ms: true, ..Sender::new(0, bitrate) }),
        ];
        for profile in short_packet_scenarios() {
            for samples in [120usize, 240] {
                for (label, mode) in &modes {
                    let report = run(&profile, 10.0, Sender { packet_samples: samples, ..*mode });
                    row(profile.name, samples, label, &report);
                }
            }
            for samples in [480usize, 960] {
                let report = run(
                    &profile,
                    10.0,
                    Sender {
                        redundancy: Redundancy::Automatic(super::redundancy::PLAN),
                        ..Sender::new(samples, bitrate)
                    },
                );
                row(profile.name, samples, "today (FEC + copies on runs)", &report);
            }
        }
        println!();
        println!("One-sided loss: 3 % on the way to the listener, a clean way back.");
        println!();
        println!("| network | packet | sender | lost packets | concealed frames | concealed ms | dropouts | rebuilt by FEC | played from copies | late | mean buffer ms | packet + codec ms | first sound ms | LSD dB | payload kbit/s | wire kbit/s (min) | recovery on at |");
        println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
        let lossy = short_packet_scenarios().into_iter().find(|p| p.name == "loss_3").unwrap();
        for samples in [120usize, 240, 480] {
            let red = Redundancy::Automatic(super::redundancy::plan_for(samples));
            for (label, feedback) in [("own incoming loss only", false), ("plus the listener's report", true)] {
                let report = run(
                    &lossy,
                    10.0,
                    Sender {
                        redundancy: red,
                        reverse: Some(clean_return()),
                        feedback,
                        ..Sender::new(samples, bitrate)
                    },
                );
                row("loss_3 one-sided", samples, label, &report);
            }
        }
    }

    #[test]
    fn steady_path_never_skips_audio() {
        let (frames, _) = talker(600);
        let arrivals: Vec<_> = (1..=600u64)
            .map(|sequence| (sequence, (sequence - 1) * 10_000 + 20_000))
            .collect();
        for (jitter_ms, adaptive) in [(10, false), (40, false), (10, true)] {
            let played = play(&frames, &arrivals, jitter_ms, adaptive);
            assert!(played.omitted.is_empty(), "{jitter_ms} {adaptive}");
            assert_eq!(played.heard.len(), 600);
            assert_eq!((played.stats.late, played.stats.concealed), (0, 0));
        }
    }

    #[test]
    fn delayed_catchup_burst_avoids_fabricated_plc_and_resyncs_cleanly_on_overflow() {
        let origin = Instant::now();
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let frame: Vec<f32> = (0..120)
            .map(|i| (i as f32 * 0.2).sin() * 0.25)
            .collect();
        let packets: Vec<Vec<u8>> = (0..120)
            .map(|_| encoder.encode_vec_float(&frame, 1500).unwrap())
            .collect();
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.configure_adaptation(true);
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        // Prime and play the first 8 packets (20 ms startup target) cleanly.
        for seq in 1..=8u64 {
            speaker.push_timed(seq, (seq - 1) * 120, seq == 1, packets[seq as usize - 1].clone(), origin);
        }
        assert!(speaker.render(origin, &mut out, 10));
        assert_eq!(speaker.last_played, Some(1));
        // Now a delayed catch-up burst of 80 packets (200 ms) arrives all at once,
        // overflowing the 160 ms (64-packet) bound while raising the adaptive target.
        let burst_at = origin + Duration::from_micros(2_500);
        for seq in 9..=88u64 {
            speaker.push_timed(seq, (seq - 1) * 120, false, packets[seq as usize - 1].clone(), burst_at);
        }
        assert_eq!(speaker.packets.len(), MAX_PACKETS);
        // The very next render must play the oldest retained real packet directly
        // with zero fabricated PLC frames and zero mid-speech hold PLC frames.
        assert!(speaker.render(burst_at, &mut out, 10));
        assert_eq!(speaker.stats.concealed, 0, "overflow must not fabricate PLC");
        assert_eq!(speaker.stats.held, 0, "full catch-up burst must not inject hold PLC");
        assert!(speaker.last_packet_played.is_some_and(|(seq, _)| seq >= 25));
    }

    #[test]
    fn adaptive_twenty_ms_floor_absorbs_mild_jitter_on_ten_ms_packets_without_plc() {
        let origin = Instant::now();
        let mut encoder = Encoder::new(48_000, Channels::Mono, Application::LowDelay).unwrap();
        let packets: Vec<Vec<u8>> = (0..200)
            .map(|n| {
                let pcm: Vec<f32> = (0..480)
                    .map(|i| ((n * 480 + i) as f32 * 0.05).sin() * 0.2)
                    .collect();
                encoder.encode_vec_float(&pcm, 1500).unwrap()
            })
            .collect();
        let mut speaker = Speaker::new(origin).unwrap();
        speaker.configure_adaptation(true);
        // Alternating 0..8 ms arrival jitter on 10 ms packets (typical internet/Iroh wobble).
        let arrivals: Vec<(u64, u64)> = (1..=200u64)
            .map(|seq| {
                let jitter = match seq % 5 {
                    0 => 8,
                    2 => 5,
                    4 => 3,
                    _ => 0,
                };
                ((seq - 1) * 10 + jitter, seq)
            })
            .collect();
        let mut next = 0;
        let mut out = [0.0; AUDIO_FRAME_SAMPLES];
        for ms in 0..=2_050u64 {
            let now = origin + Duration::from_millis(ms);
            while arrivals.get(next).is_some_and(|&(at, _)| at <= ms) {
                let seq = arrivals[next].1;
                speaker.push_timed(seq, (seq - 1) * 480, seq == 1, packets[seq as usize - 1].clone(), now);
                next += 1;
            }
            if ms % 2 == 0 {
                if speaker.last_packet_played.is_some_and(|(seq, _)| seq == 200) {
                    break;
                }
                speaker.render(now, &mut out, 10);
            }
        }
        assert_eq!(speaker.stats.late, 0, "8 ms jitter must retain the 20 ms cushion");
        assert_eq!(speaker.stats.concealed, 0, "no PLC needed for mild arrival jitter");
        assert_eq!(speaker.last_packet_played.unwrap().0, 200);
        assert_eq!(speaker.buffer_target_ms(10), 20);
    }
}
