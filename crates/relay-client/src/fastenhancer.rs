//! The Quality and Balanced noise suppression: FastEnhancer Students (MIT;
//! `vendor/models/fastenhancer`) run with tract, behind the same
//! `noise_suppressor::Suppressor` interface as RNNoise.
//!
//! The graphs take raw 48 kHz samples, one hop at a time, with their own
//! transform inside: 320 samples a hop for Quality (`mix90`), 512 for
//! Balanced (`small`). `Stream` cuts Relay's 480-sample blocks into those
//! hops, which costs as many samples of delay as a block can leave over.
//!
//! The model runs on the voice worker itself. A thread of its own, as Studio
//! has, would cost 10 ms more delay, which is more than these models add in
//! all. So a PC that cannot keep up must not hold the voice back: `Load`
//! watches how much of the time the model takes and steps down from Quality
//! to Balanced, then to RNNoise. RNNoise, delayed to the model's delay, also
//! stands in while the model is built (about 50 ms, in the background).
use crate::dpdfnet::crossfade;
use crate::noise_suppressor::{RnNoise, Suppressor, BLOCK};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tract_onnx::prelude::*;

static MIX90: &[u8] = include_bytes!("../../../vendor/models/fastenhancer/mix90.onnx");
static SMALL: &[u8] = include_bytes!("../../../vendor/models/fastenhancer/small.onnx");

/// RNNoise is one block late.
const RNNOISE_DELAY: usize = BLOCK;
/// A stream started mid-call is used once its state has settled.
const WARM_UP_BLOCKS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Variant {
    /// mix90: 516 000 parameters, the cleanest voice in Benjamin's blind test.
    Quality = 0,
    /// small: about a third of the processor time.
    Balanced = 1,
}

impl Variant {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Quality => MIX90,
            Self::Balanced => SMALL,
        }
    }
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Quality => "fastenhancer-mix90",
            Self::Balanced => "fastenhancer-small",
        }
    }
    /// Samples per run of the graph.
    const fn hop(self) -> usize {
        match self {
            Self::Quality => 320,
            Self::Balanced => 512,
        }
    }
    /// How far the graph's output follows its input.
    const fn model_delay(self) -> usize {
        match self {
            Self::Quality => 704,
            Self::Balanced => 512,
        }
    }
    /// Output that must be ready before the first block, so that every block
    /// finds 480 samples: the most input that blocks can leave unprocessed.
    const fn reserve(self) -> usize {
        self.hop() - gcd(self.hop(), BLOCK)
    }
    /// 18 ms for Quality, 20.7 ms for Balanced
    /// (`declared_delays_match_the_output`).
    pub(crate) const fn delay_samples(self) -> usize {
        self.reserve() + self.model_delay()
    }
    /// The lighter model to use when this one is too slow.
    const fn lighter(self) -> Option<Self> {
        match self {
            Self::Quality => Some(Self::Balanced),
            Self::Balanced => None,
        }
    }
}

const fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

// ------------------------------------------------------------------ model

struct Model {
    plan: Arc<TypedSimplePlan>,
    /// The state each stream starts from, all zero.
    caches: TVec<TValue>,
}

fn load(variant: Variant) -> Result<Model, String> {
    let model = tract_onnx::onnx()
        .model_for_read(&mut variant.bytes())
        .map_err(|e| format!("read ONNX: {e}"))?;
    let mut shapes = Vec::with_capacity(model.inputs.len());
    for index in 0..model.inputs.len() {
        let shape = model
            .input_fact(index)
            .and_then(|fact| fact.shape.as_concrete_finite())
            .map_err(|e| format!("input {index}: {e}"))?
            .ok_or_else(|| format!("input {index} has no fixed shape"))?;
        shapes.push(shape);
    }
    let expected = [1, variant.hop()];
    if shapes.len() < 2 || shapes[0].as_slice() != expected.as_slice() || model.outputs.len() != shapes.len() {
        return Err(format!("unexpected inputs {shapes:?}"));
    }
    let caches = shapes[1..]
        .iter()
        .map(|shape| Tensor::zero::<f32>(shape).map(TValue::from))
        .collect::<TractResult<TVec<_>>>()
        .map_err(|e| format!("state: {e}"))?;
    let plan = model
        .into_optimized()
        .and_then(|model| model.into_runnable())
        .map_err(|e| format!("build: {e}"))?;
    Ok(Model { plan, caches })
}

static MODELS: [OnceLock<Result<Arc<Model>, String>>; 2] = [OnceLock::new(), OnceLock::new()];
static LOADING: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

/// Builds the model now, or waits for the loader that is building it.
fn load_blocking(variant: Variant) -> Result<Arc<Model>, String> {
    MODELS[variant as usize]
        .get_or_init(|| {
            let loaded = load(variant).map(Arc::new);
            if let Err(error) = &loaded {
                eprintln!("Noise suppression: {} failed to load: {error}", variant.name());
            }
            loaded
        })
        .clone()
}

/// Starts building the model on its own thread, once; never blocks.
fn request(variant: Variant) {
    let index = variant as usize;
    if MODELS[index].get().is_some() || LOADING[index].swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name(format!("relay-{}-load", variant.name()))
        .spawn(move || {
            let _ = load_blocking(variant);
        });
    if spawned.is_err() {
        LOADING[index].store(false, Ordering::Release);
    }
}

/// Starts building the model a call with this setting will use.
pub(crate) fn prepare(variant: Variant) {
    if let Some(variant) = APP_TOO_SLOW.first_allowed(Some(variant)) {
        request(variant);
    }
}

// ----------------------------------------------------------------- stream

/// One stream through a model: 480 samples in, 480 samples out,
/// `Variant::delay_samples` late.
struct Stream {
    model: Arc<Model>,
    variant: Variant,
    caches: TVec<TValue>,
    waiting: Vec<f32>,
    ready: VecDeque<f32>,
}

impl Stream {
    fn new(model: Arc<Model>, variant: Variant) -> Self {
        Self {
            caches: model.caches.clone(),
            model,
            variant,
            waiting: Vec::with_capacity(variant.hop() + BLOCK),
            ready: std::iter::repeat_n(0.0, variant.reserve()).collect(),
        }
    }

    fn process(&mut self, block: &[f32; BLOCK]) -> Result<[f32; BLOCK], String> {
        let hop = self.variant.hop();
        self.waiting.extend_from_slice(block);
        while self.waiting.len() >= hop {
            let input = Tensor::from_shape(&[1, hop], &self.waiting[..hop]).map_err(|e| e.to_string())?;
            self.waiting.drain(..hop);
            let mut inputs: TVec<TValue> = tvec!(input.into());
            inputs.extend(self.caches.drain(..));
            let mut outputs = self.model.plan.run(inputs).map_err(|e| format!("run: {e}"))?;
            let voice = outputs.remove(0);
            self.caches = outputs;
            let voice = voice.to_plain_array_view::<f32>().map_err(|e| e.to_string())?;
            if voice.len() != hop || voice.iter().any(|sample| !sample.is_finite()) {
                return Err("unusable output".into());
            }
            self.ready.extend(voice.iter());
        }
        if self.ready.len() < BLOCK {
            return Err("too little output".into());
        }
        let mut out = [0.0; BLOCK];
        for (to, from) in out.iter_mut().zip(self.ready.drain(..BLOCK)) {
            *to = from;
        }
        Ok(out)
    }
}

// ------------------------------------------------------------------- load

/// The share of the time the model takes over the last half second. One slow
/// block (another program got the processor) counts for at most two blocks,
/// so it takes a PC that is really too slow to step down.
#[derive(Default)]
struct Load {
    spent: VecDeque<Duration>,
}

impl Load {
    const BLOCKS: usize = 48;
    const BLOCK_TIME: Duration = Duration::from_millis(10);
    /// The rest of the voice worker (echo, encoding, sending) needs its part.
    const MOST_PERCENT: u32 = 70;

    /// True when the model takes too much of the time.
    fn record(&mut self, spent: Duration) -> bool {
        self.spent.push_back(spent.min(Self::BLOCK_TIME * 2));
        if self.spent.len() > Self::BLOCKS {
            self.spent.pop_front();
        }
        self.spent.len() == Self::BLOCKS
            && self.spent.iter().sum::<Duration>() * 100
                > Self::BLOCK_TIME * Self::BLOCKS as u32 * Self::MOST_PERCENT
    }
}

/// The models found too slow. The app's is process-wide: later calls start
/// on the lighter model instead of falling behind again.
struct TooSlow([AtomicBool; 2]);

static APP_TOO_SLOW: TooSlow = TooSlow([AtomicBool::new(false), AtomicBool::new(false)]);

impl TooSlow {
    fn first_allowed(&self, mut variant: Option<Variant>) -> Option<Variant> {
        while let Some(slow) = variant.filter(|variant| self.0[*variant as usize].load(Ordering::Acquire)) {
            variant = slow.lighter();
        }
        variant
    }
}

// ------------------------------------------------------------- suppressor

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Kind {
    pub(crate) variant: Variant,
    /// The app's suppressor: the model is built in the background and a
    /// lighter one takes over on a slow PC. Off (bench, tests): built before
    /// the first block and never swapped.
    pub(crate) guarded: bool,
}

/// RNNoise at a chosen delay.
struct StandIn {
    rnnoise: RnNoise,
    /// Enough for the longest delay; a shorter one reads from further back.
    line: VecDeque<f32>,
    /// RNNoise answers one block later than it is asked, the models one
    /// more: its verdict waits here for the sound it belongs to.
    voices: [f32; 2],
}

impl StandIn {
    const LINE: usize = Variant::Balanced.delay_samples() - RNNOISE_DELAY + BLOCK;

    fn new() -> Self {
        Self {
            rnnoise: RnNoise::new(),
            line: std::iter::repeat_n(0.0, Self::LINE).collect(),
            voices: [0.0; 2],
        }
    }

    fn process(&mut self, input: &[f32; BLOCK], delay: usize) -> [f32; BLOCK] {
        let mut block = *input;
        self.rnnoise.process(&mut block);
        self.voices = [self.voices[1], self.rnnoise.voice_probability().unwrap_or(0.0)];
        self.line.drain(..BLOCK);
        self.line.extend(block);
        let start = Self::LINE - BLOCK - (delay - RNNOISE_DELAY);
        let mut out = [0.0; BLOCK];
        for (to, from) in out.iter_mut().zip(self.line.range(start..start + BLOCK)) {
            *to = *from;
        }
        out
    }
}

pub(crate) struct FastEnhancer {
    /// The model being used and the one warming up to take over.
    active: Option<Stream>,
    pending: Option<(Stream, usize)>,
    /// The model this suppressor wants; `None`: RNNoise only.
    wanted: Option<Variant>,
    /// What the output follows its input by, now.
    delay: usize,
    stand_in: StandIn,
    load: Load,
    too_slow: Option<&'static TooSlow>,
}

impl FastEnhancer {
    pub(crate) fn new(kind: Kind) -> Self {
        Self::with(kind, &APP_TOO_SLOW)
    }

    fn with(kind: Kind, too_slow: &'static TooSlow) -> Self {
        let too_slow = kind.guarded.then_some(too_slow);
        let wanted = match too_slow {
            Some(too_slow) => too_slow.first_allowed(Some(kind.variant)),
            None => Some(kind.variant),
        };
        let active = wanted.and_then(|variant| {
            let model = if kind.guarded {
                request(variant);
                MODELS[variant as usize].get().cloned()?
            } else {
                load_blocking(variant)
            };
            model.ok().map(|model| Stream::new(model, variant))
        });
        Self {
            active,
            pending: None,
            wanted,
            delay: wanted.unwrap_or(kind.variant).delay_samples(),
            stand_in: StandIn::new(),
            load: Load::default(),
            too_slow,
        }
    }

    /// Goes on to the lighter model; RNNoise stands in until it is ready.
    fn give_up(&mut self, variant: Variant, why: &str) {
        self.active = None;
        self.pending = None;
        self.load = Load::default();
        self.wanted = variant.lighter();
        if let Some(too_slow) = self.too_slow {
            too_slow.0[variant as usize].store(true, Ordering::Release);
            self.wanted = too_slow.first_allowed(self.wanted);
        }
        eprintln!(
            "Noise suppression: {} {why}; switching to {}",
            variant.name(),
            self.wanted.map_or("RNNoise (Enhanced's suppressor)", Variant::name)
        );
        if let Some(next) = self.wanted {
            request(next);
        }
    }

    /// Feeds the model that is to take over, and starts one that is ready.
    /// Returns its output once it has settled.
    fn warm_up(&mut self, input: &[f32; BLOCK]) -> Option<[f32; BLOCK]> {
        if let (None, None, Some(variant)) = (&self.active, &self.pending, self.wanted) {
            match MODELS[variant as usize].get().cloned() {
                Some(Ok(model)) => self.pending = Some((Stream::new(model, variant), 0)),
                Some(Err(_)) => self.give_up(variant, "could not be loaded"),
                None => request(variant),
            }
        }
        let (stream, fed) = self.pending.as_mut()?;
        *fed += 1;
        let settled = *fed > WARM_UP_BLOCKS;
        match stream.process(input) {
            Ok(out) if settled => {
                self.active = self.pending.take().map(|(stream, _)| stream);
                Some(out)
            }
            Ok(_) => None,
            Err(error) => {
                let variant = stream.variant;
                self.give_up(variant, &format!("failed ({error})"));
                None
            }
        }
    }
}

impl Suppressor for FastEnhancer {
    fn process(&mut self, block: &mut [f32; BLOCK]) {
        let input = block.map(|sample| if sample.is_finite() { sample.clamp(-1.0, 1.0) } else { 0.0 });
        // RNNoise runs all the time (0.04 ms), so it never takes over cold.
        let stand_in = self.stand_in.process(&input, self.delay);

        let started = Instant::now();
        let mut out = stand_in;
        if let Some(stream) = self.active.as_mut() {
            let variant = stream.variant;
            match stream.process(&input) {
                Ok(model) => {
                    out = model;
                    if self.too_slow.is_some() && self.load.record(started.elapsed()) {
                        out = crossfade(&model, &stand_in);
                        self.give_up(variant, "takes too much of this PC's processor time");
                    }
                }
                Err(error) => self.give_up(variant, &format!("failed ({error})")),
            }
        } else if let Some(model) = self.warm_up(&input) {
            out = crossfade(&stand_in, &model);
            self.delay = self.active.as_ref().map_or(self.delay, |stream| stream.variant.delay_samples());
        }
        *block = out.map(|sample| sample.clamp(-1.0, 1.0));
    }

    fn delay_samples(&self) -> usize {
        self.delay
    }

    fn name(&self) -> &'static str {
        self.active.as_ref().map_or("rnnoise", |stream| stream.variant.name())
    }

    /// RNNoise's: the models give none, and the voice gate knows this one.
    fn voice_probability(&self) -> Option<f32> {
        Some(self.stand_in.voices[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    const BOTH: [Variant; 2] = [Variant::Quality, Variant::Balanced];

    fn run(suppressor: &mut dyn Suppressor, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(input.len());
        for chunk in input.as_chunks::<BLOCK>().0 {
            let mut block = *chunk;
            suppressor.process(&mut block);
            out.extend_from_slice(&block);
        }
        out
    }

    fn talker(seconds: f32) -> Vec<f32> {
        crate::voice_test_signals::talker(seconds, (105.0, 135.0), 13, 0.3)
    }

    fn fresh_marks() -> &'static TooSlow {
        Box::leak(Box::new(TooSlow([AtomicBool::new(false), AtomicBool::new(false)])))
    }

    #[test]
    fn embedded_models_are_the_vendored_files() {
        for (variant, bytes, sha) in [
            (Variant::Quality, 2_089_274, "5ccb219e92ca15ec3226d8f89745ef89f4c2abc4bf71465c1fd123ec9bf8b7e6"),
            (Variant::Balanced, 866_956, "02986810bd4ecfa0b1faf3d69cf874739068ab8579f6e8ebf0671cd102f0bf86"),
        ] {
            let hex: String = Sha256::digest(variant.bytes()).iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!((variant.bytes().len(), hex.as_str()), (bytes, sha), "{variant:?}");
        }
    }

    /// The model's voice and RNNoise's, which stands in for it, both come at
    /// the declared delay, so a change between them moves nothing.
    #[test]
    fn declared_delays_match_the_output() {
        use crate::audio_bench::measure_delay_between;
        assert_eq!(BOTH.map(Variant::delay_samples), [864, 992]);
        let voice = talker(3.0);
        for variant in BOTH {
            let declared = variant.delay_samples();
            let mut model = FastEnhancer::new(Kind { variant, guarded: false });
            assert_eq!(model.delay_samples(), declared);
            let measured = measure_delay_between(&voice, &run(&mut model, &voice), declared - 200, declared + 200);
            assert!(measured.abs_diff(declared) <= 24, "{variant:?}: declared {declared}, measured {measured}");

            let mut line = StandIn::new();
            let stand_in: Vec<f32> = voice.as_chunks::<BLOCK>().0.iter().flat_map(|b| line.process(b, declared)).collect();
            let measured = measure_delay_between(&voice, &stand_in, declared - 200, declared + 200);
            assert!(measured.abs_diff(declared) <= 24, "{variant:?} stand-in: declared {declared}, measured {measured}");
        }
    }

    #[test]
    fn a_slow_pc_steps_down_from_quality_to_balanced_to_rnnoise() {
        let marks = fresh_marks();
        for variant in BOTH {
            load_blocking(variant).unwrap();
        }
        let kind = Kind { variant: Variant::Quality, guarded: true };
        let mut suppressor = FastEnhancer::with(kind, marks);
        let voice = talker(1.0);
        assert_eq!(suppressor.name(), "fastenhancer-mix90");
        suppressor.give_up(Variant::Quality, "is too slow (test)");
        assert_eq!(suppressor.name(), "rnnoise");
        let out = run(&mut suppressor, &voice[..BLOCK * (WARM_UP_BLOCKS + 1)]);
        assert!(out.iter().all(|sample| sample.is_finite()));
        assert_eq!((suppressor.name(), suppressor.delay_samples()), ("fastenhancer-small", 992));
        // The next call does not try Quality again.
        assert_eq!(FastEnhancer::with(kind, marks).name(), "fastenhancer-small");
        suppressor.give_up(Variant::Balanced, "is too slow (test)");
        run(&mut suppressor, &voice);
        assert_eq!((suppressor.name(), suppressor.delay_samples()), ("rnnoise", 992));
        assert_eq!(FastEnhancer::with(kind, marks).name(), "rnnoise");
    }

    #[test]
    fn only_a_lasting_load_counts_as_too_slow() {
        let ms = Duration::from_millis;
        let mut load = Load::default();
        // Quality's rhythm (one hop, then two) on a PC that just manages.
        assert!(!(0..200).any(|n| load.record(ms(if n % 2 == 0 { 4 } else { 8 }))));
        // Another program holds the processor for a moment.
        assert!(!load.record(ms(300)) && !(0..50).any(|_| load.record(ms(6))));
        // Three quarters of the time, and it stays so.
        assert!((0..Load::BLOCKS).any(|n| load.record(ms(if n % 2 == 0 { 5 } else { 11 }))));
    }

    #[test]
    fn broken_input_does_not_stop_the_voice() {
        for variant in BOTH {
            let mut suppressor = FastEnhancer::new(Kind { variant, guarded: false });
            let mut block = [f32::NAN; BLOCK];
            suppressor.process(&mut block);
            suppressor.process(&mut [f32::INFINITY; BLOCK]);
            let voice = talker(1.0);
            let out = run(&mut suppressor, &voice);
            assert_eq!(suppressor.name(), variant.name());
            let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
            let kept = energy(&out) / energy(&voice);
            assert!((0.2..2.0).contains(&kept), "{variant:?} kept {kept}");
        }
    }
}
