//! Removes one pitch period from steady voiced speech, so a listener can catch
//! up the 10 ms that "Keep the beginning of words" adds to a sentence without
//! changing pitch or timbre. Same principle as WebRTC NetEq's accelerate:
//! consecutive pitch periods of a vowel are nearly identical, so one can be
//! cross-faded into the next. Pure functions on decoded PCM; no state.
use relay_protocol::AUDIO_SAMPLE_RATE;

/// Shortest period searched: 2.5 ms (400 Hz).
pub(crate) const MIN_LAG: usize = AUDIO_SAMPLE_RATE as usize / 400;
/// Longest period searched: 10 ms (100 Hz). The cut needs two whole periods.
pub(crate) const MAX_LAG: usize = AUDIO_SAMPLE_RATE as usize / 100;
/// Normalised correlation between two consecutive periods for a cut.
const VOICED: f32 = 0.9;
/// Below about -50 dBFS RMS a frame is a pause, left to the quiet skip.
const MIN_RMS: f32 = 0.003;
const COARSE: usize = 4;
const MAX_CREST: f32 = 8.0;

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
    for (&x, &y) in a.iter().zip(b) {
        ab += f64::from(x) * f64::from(y);
        aa += f64::from(x) * f64::from(x);
        bb += f64::from(y) * f64::from(y);
    }
    if aa <= 0.0 || bb <= 0.0 {
        return 0.0;
    }
    (ab / (aa * bb).sqrt()) as f32
}

/// The pitch period to remove from the start of `pcm`, if `pcm` holds at least
/// two steady periods of voiced speech and that period fits `max_remove`.
pub(crate) fn find_period(pcm: &[f32], max_remove: usize) -> Option<usize> {
    let max_lag = MAX_LAG.min(pcm.len() / 2).min(max_remove);
    if max_lag < MIN_LAG || pcm.iter().any(|sample| !sample.is_finite()) {
        return None;
    }
    let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
    // Vowels peak a few times above their RMS; clicks and pops far more.
    let peak = pcm.iter().fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    if rms < MIN_RMS || peak > MAX_CREST * rms {
        return None;
    }
    // Coarse search on a 12 kHz average, then refine at 48 kHz.
    let coarse: Vec<f32> = pcm
        .chunks_exact(COARSE)
        .map(|chunk| chunk.iter().sum::<f32>() / COARSE as f32)
        .collect();
    let score = |samples: &[f32], lag: usize| correlation(&samples[..lag], &samples[lag..2 * lag]);
    let lags: Vec<(usize, f32)> = (MIN_LAG.div_ceil(COARSE)..=max_lag / COARSE)
        .map(|lag| (lag * COARSE, score(&coarse, lag)))
        .collect();
    let top = lags.iter().map(|&(_, value)| value).fold(f32::MIN, f32::max);
    // Whole multiples of the period peak almost as high; cut the shortest.
    let peak = |index: usize| {
        let value = lags[index].1;
        value >= top - 0.03
            && (index == 0 || lags[index - 1].1 <= value)
            && lags.get(index + 1).is_none_or(|next| next.1 <= value)
    };
    let best = lags[(0..lags.len()).find(|&index| peak(index))?].0;
    let low = best.saturating_sub(COARSE).max(MIN_LAG);
    let high = (best + COARSE).min(max_lag);
    let (mut lag, mut value) = (0, f32::MIN);
    for candidate in low..=high {
        let candidate_score = score(pcm, candidate);
        if candidate_score > value {
            (lag, value) = (candidate, candidate_score);
        }
    }
    (value >= VOICED).then_some(lag)
}

/// Removes `period` samples from the start of `pcm` in place: the first period
/// is cross-faded into the second with a raised cosine, then the rest follows.
/// Returns the new length. The first sample is unchanged, so the join to the
/// audio already played is continuous; the last cross-faded sample leads into
/// the sample that followed it.
pub(crate) fn remove_period(pcm: &mut [f32], period: usize) -> usize {
    assert!(period > 0 && 2 * period <= pcm.len());
    for i in 0..period {
        let w = 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / period as f32).cos();
        pcm[i] = pcm[i] * (1.0 - w) + pcm[i + period] * w;
    }
    pcm.copy_within(2 * period.., period);
    pcm.len() - period
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vowel(pitch_hz: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| {
                let t = i as f32 / AUDIO_SAMPLE_RATE as f32;
                let phase = 2.0 * std::f32::consts::PI * pitch_hz * t;
                0.2 * phase.sin() + 0.1 * (2.0 * phase).sin() + 0.05 * (3.0 * phase + 0.4).sin()
            })
            .collect()
    }

    fn noise(samples: usize, seed: u32) -> Vec<f32> {
        let mut state = seed;
        (0..samples)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state as f32 / u32::MAX as f32 - 0.5) * 0.4
            })
            .collect()
    }

    #[test]
    fn finds_the_pitch_period_of_male_and_female_vowels() {
        for pitch in [105.0f32, 120.0, 180.0, 220.0, 350.0] {
            let expected = (AUDIO_SAMPLE_RATE as f32 / pitch).round() as usize;
            let found = find_period(&vowel(pitch, 960), 960).unwrap();
            // A whole multiple of the period is just as periodic; either is a clean cut.
            let off = found % expected;
            assert!(off <= 2 || expected - off <= 2, "{pitch} Hz: {found} vs {expected}");
            assert!((MIN_LAG..=MAX_LAG).contains(&found));
        }
    }

    #[test]
    fn noise_clicks_silence_and_too_long_periods_are_never_cut() {
        assert_eq!(find_period(&noise(960, 7), 960), None, "fricative-like noise");
        let mut clicks = vec![0.0; 960];
        for at in [100, 333, 700] {
            clicks[at] = 0.8;
        }
        assert_eq!(find_period(&clicks, 960), None, "click train");
        assert_eq!(find_period(&[0.0; 960], 960), None, "silence");
        assert_eq!(find_period(&vowel(150.0, 960), 0), None, "no budget");
        // 150 Hz is 320 samples; a 200-sample budget cannot hold it.
        assert_eq!(find_period(&vowel(150.0, 960), 200), None, "period over budget");
        let mut broken = vowel(150.0, 960);
        broken[5] = f32::NAN;
        assert_eq!(find_period(&broken, 960), None);
    }

    #[test]
    fn the_cut_keeps_pitch_and_has_no_larger_step_than_the_signal() {
        let mut pcm = vowel(220.0, 960);
        let largest_step = |pcm: &[f32]| {
            pcm.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max)
        };
        let before = largest_step(&pcm);
        let first = pcm[0];
        let period = find_period(&pcm, 960).unwrap();
        let len = remove_period(&mut pcm, period);
        assert_eq!(len, 960 - period);
        assert_eq!(pcm[0], first, "the join to played audio is untouched");
        assert!(largest_step(&pcm[..len]) <= before * 1.05);
        // Still the same pitch after the cut.
        let again = find_period(&pcm[..len], len).unwrap();
        assert!(again % period <= 2 || period - again % period <= 2);
    }
}
