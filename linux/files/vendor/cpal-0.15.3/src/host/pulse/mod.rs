//! PulseAudio, and PipeWire through the same protocol: what a Linux desktop
//! mixes its sound with. Each stream has a thread with a connection of its own.

extern crate libpulse_binding as pulse;

use self::pulse::callbacks::ListResult;
use self::pulse::channelmap::Map;
use self::pulse::context::{Context, FlagSet as ContextFlags, State as ContextState};
use self::pulse::def::BufferAttr;
use self::pulse::mainloop::standard::{IterateResult, Mainloop};
use self::pulse::proplist::Proplist;
use self::pulse::sample::{Format, Spec};
use self::pulse::stream::{FlagSet, PeekResult, SeekMode, State, Stream as PulseStream};
use self::pulse::time::MicroSeconds;
use crate::traits::{DeviceTrait, HostTrait, StreamTrait};
use crate::{
    BackendSpecificError, BufferSize, BuildStreamError, Data, DefaultStreamConfigError,
    DeviceNameError, DevicesError, InputCallbackInfo, InputStreamTimestamp, OutputCallbackInfo,
    OutputStreamTimestamp, PauseStreamError, PlayStreamError, SampleFormat, SampleRate,
    StreamConfig, StreamError, StreamInstant, SupportedBufferSize, SupportedStreamConfig,
    SupportedStreamConfigRange, SupportedStreamConfigsError,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::vec::IntoIter as VecIntoIter;

pub type Devices = VecIntoIter<Device>;
pub type SupportedInputConfigs = VecIntoIter<SupportedStreamConfigRange>;
pub type SupportedOutputConfigs = VecIntoIter<SupportedStreamConfigRange>;

/// Called first on each stream's thread, for a program that has its own way
/// to ask for more processor time.
pub static STREAM_THREAD: OnceLock<fn()> = OnceLock::new();

const GONE: &str = "the desktop's sound server (PulseAudio or PipeWire) cannot be reached";

fn failed(description: impl Into<String>) -> BackendSpecificError {
    BackendSpecificError { description: description.into() }
}

/// A connection to the sound server, driven by the thread that made it.
struct Connection {
    context: Context,
    mainloop: Mainloop,
}

impl Connection {
    fn open() -> Result<Self, BackendSpecificError> {
        let mainloop = Mainloop::new().ok_or_else(|| failed(GONE))?;
        let mut about = Proplist::new().ok_or_else(|| failed(GONE))?;
        let _ = about.set_str("application.name", "Relay");
        let _ = about.set_str("application.icon_name", "relay");
        let mut context = Context::new_with_proplist(&mainloop, "Relay", &about).ok_or_else(|| failed(GONE))?;
        context.connect(None, ContextFlags::NOFLAGS, None).map_err(|_| failed(GONE))?;
        let mut this = Self { context, mainloop };
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match this.context.get_state() {
                ContextState::Ready => return Ok(this),
                ContextState::Failed | ContextState::Terminated => return Err(failed(GONE)),
                _ if Instant::now() > deadline => return Err(failed(GONE)),
                _ => this.turn(Duration::from_millis(50))?,
            }
        }
    }

    /// Does what is waiting, or waits for as long as `limit` for something.
    fn turn(&mut self, limit: Duration) -> Result<(), BackendSpecificError> {
        let limit = MicroSeconds(limit.as_micros() as u64);
        if self.mainloop.prepare(Some(limit)).is_err() || self.mainloop.poll().is_err() {
            return Err(failed(GONE));
        }
        match self.mainloop.dispatch() {
            Ok(_) => Ok(()),
            Err(_) => Err(failed(GONE)),
        }
    }

    fn wait<T>(&mut self, answer: &Rc<RefCell<Option<T>>>) -> Result<T, BackendSpecificError> {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(answer) = answer.borrow_mut().take() {
                return Ok(answer);
            }
            if self.context.get_state() != ContextState::Ready || Instant::now() > deadline {
                return Err(failed(GONE));
            }
            self.turn(Duration::from_millis(50))?;
        }
    }

    fn devices(&mut self) -> Result<Vec<Device>, BackendSpecificError> {
        let introspect = self.context.introspect();
        let mut found = Vec::new();
        for input in [true, false] {
            let answer = Rc::new(RefCell::new(None));
            let given = answer.clone();
            let list = RefCell::new(Vec::new());
            // The two lists only differ in the type of their items.
            macro_rules! collect {
                ($item:ident, $skip:expr) => {
                    move |result: ListResult<_>| match result {
                        ListResult::Item($item) => {
                            if $skip {
                                return;
                            }
                            let Some(id) = $item.name.as_deref() else { return };
                            let bus = $item.proplist.get_str("device.bus").unwrap_or_default();
                            let api = $item.proplist.get_str("device.api").unwrap_or_default();
                            list.borrow_mut().push(Device {
                                id: id.to_owned(),
                                name: $item.description.as_deref().unwrap_or(id).to_owned(),
                                input,
                                bluetooth: bus == "bluetooth" || api.starts_with("bluez"),
                                rate: $item.sample_spec.rate,
                                channels: $item.sample_spec.channels,
                            });
                        }
                        _ => *given.borrow_mut() = Some(list.take()),
                    }
                };
            }
            // Dropping what these return does not end the question.
            if input {
                // What the speakers play is not a microphone.
                introspect.get_source_info_list(collect!(source, source.monitor_of_sink.is_some()));
            } else {
                // The server's stand-in for when there is no speaker at all.
                introspect.get_sink_info_list(collect!(sink, sink.name.as_deref() == Some("auto_null")));
            }
            found.extend(self.wait(&answer)?);
        }
        Ok(found)
    }

    fn default_device(&mut self, input: bool) -> Result<Option<Device>, BackendSpecificError> {
        let answer = Rc::new(RefCell::new(None));
        let given = answer.clone();
        let _question = self.context.introspect().get_server_info(move |server| {
            let name = if input { &server.default_source_name } else { &server.default_sink_name };
            *given.borrow_mut() = Some(name.as_deref().map(str::to_owned));
        });
        let name = self.wait(&answer)?;
        let mut devices = self.devices()?;
        devices.retain(|device| device.input == input);
        // With no microphone the server names the sound of a speaker instead.
        let chosen = devices.iter().position(|device| Some(&device.id) == name.as_ref());
        Ok(chosen.map(|index| devices.swap_remove(index)))
    }
}

/// The default Linux host.
#[derive(Debug)]
pub struct Host;

impl Host {
    pub fn new() -> Result<Self, crate::HostUnavailable> {
        Ok(Host)
    }
}

impl HostTrait for Host {
    type Devices = Devices;
    type Device = Device;

    fn is_available() -> bool {
        true
    }

    fn devices(&self) -> Result<Self::Devices, DevicesError> {
        Ok(Connection::open()?.devices()?.into_iter())
    }

    fn default_input_device(&self) -> Option<Self::Device> {
        Connection::open().ok()?.default_device(true).ok()?
    }

    fn default_output_device(&self) -> Option<Self::Device> {
        Connection::open().ok()?.default_device(false).ok()?
    }
}

#[derive(Clone, Debug)]
pub struct Device {
    id: String,
    name: String,
    input: bool,
    bluetooth: bool,
    rate: u32,
    channels: u8,
}

impl Device {
    /// The name the server knows it by, which stays the same after a restart.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn is_bluetooth(&self) -> bool {
        self.bluetooth
    }

    fn config(&self, input: bool) -> Option<SupportedStreamConfig> {
        (self.input == input).then(|| SupportedStreamConfig {
            // Speech and calls use the front pair of a surround system.
            channels: u16::from(self.channels.clamp(1, 2)),
            sample_rate: SampleRate(self.rate.clamp(8_000, 192_000)),
            // 2.5 ms to a second; the server has the last word.
            buffer_size: SupportedBufferSize::Range { min: self.rate / 400, max: self.rate },
            sample_format: SampleFormat::F32,
        })
    }

    fn configs(&self, input: bool) -> VecIntoIter<SupportedStreamConfigRange> {
        // The server converts, so every ordinary format is right.
        let of = |channels| {
            self.config(input).map(|config| SupportedStreamConfigRange {
                channels,
                min_sample_rate: SampleRate(8_000),
                max_sample_rate: SampleRate(192_000),
                buffer_size: config.buffer_size,
                sample_format: SampleFormat::F32,
            })
        };
        [1, 2].into_iter().filter_map(of).collect::<Vec<_>>().into_iter()
    }

    fn open<F>(&self, config: &StreamConfig, format: SampleFormat, input: bool, run: F) -> Result<Stream, BuildStreamError>
    where
        F: FnOnce(Order) + Send + 'static,
    {
        if self.input != input {
            return Err(BuildStreamError::StreamConfigNotSupported);
        }
        let format = match format {
            SampleFormat::F32 => Format::FLOAT32NE,
            SampleFormat::I16 => Format::S16NE,
            SampleFormat::I32 => Format::S32NE,
            SampleFormat::U8 => Format::U8,
            _ => return Err(BuildStreamError::StreamConfigNotSupported),
        };
        let channels = u8::try_from(config.channels).map_err(|_| BuildStreamError::StreamConfigNotSupported)?;
        let spec = Spec { format, channels, rate: config.sample_rate.0 };
        if !spec.is_valid() {
            return Err(BuildStreamError::StreamConfigNotSupported);
        }
        let frames = match config.buffer_size {
            BufferSize::Fixed(0) => return Err(BuildStreamError::StreamConfigNotSupported),
            BufferSize::Fixed(frames) => frames,
            BufferSize::Default => config.sample_rate.0 / 100,
        };
        let playing = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (ready, opened) = mpsc::channel();
        let order = Order {
            device: self.id.clone(),
            spec,
            piece: frames * spec.frame_size() as u32,
            playing: playing.clone(),
            stop: stop.clone(),
            ready,
        };
        let thread = std::thread::Builder::new()
            .name(if input { "relay-capture" } else { "relay-playback" }.into())
            .spawn(move || {
                if let Some(hook) = STREAM_THREAD.get() {
                    hook();
                }
                run(order)
            })
            .map_err(|error| failed(error.to_string()))?;
        let stream = Stream { playing, stop, thread: Some(thread) };
        match opened.recv() {
            Ok(Ok(())) => Ok(stream),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(failed(GONE).into()),
        }
    }
}

struct Order {
    device: String,
    spec: Spec,
    /// Bytes the program would like to handle at a time.
    piece: u32,
    playing: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    ready: mpsc::Sender<Result<(), BuildStreamError>>,
}

/// How a stream's thread ended, other than by being told to.
fn ended(gone: bool) -> StreamError {
    if gone {
        StreamError::DeviceNotAvailable
    } else {
        failed(GONE).into()
    }
}

struct Open {
    stream: PulseStream,
    connection: Connection,
    corked: bool,
    began: Instant,
}

impl Open {
    fn new(order: &Order, input: bool) -> Result<Self, BuildStreamError> {
        let mut connection = Connection::open()?;
        let mut map = Map::default();
        map.init_auto(order.spec.channels, Default::default());
        let name = if input { "Microphone" } else { "Voice and sounds" };
        let mut stream = PulseStream::new(&mut connection.context, name, &order.spec, Some(&map))
            .ok_or_else(|| failed("the sound server refused the format"))?;
        let unset = u32::MAX;
        // Another device is Relay's choice or the person's, never the server's:
        // a microphone they did not choose must not take over by itself.
        let flags = FlagSet::START_CORKED | FlagSet::ADJUST_LATENCY | FlagSet::DONT_MOVE
            | FlagSet::AUTO_TIMING_UPDATE | FlagSet::INTERPOLATE_TIMING;
        let connected = if input {
            let buffer = BufferAttr { maxlength: unset, tlength: unset, prebuf: unset, minreq: unset, fragsize: order.piece };
            stream.connect_record(Some(&order.device), Some(&buffer), flags)
        } else {
            let buffer = playback_buffer(order.piece * 4, order.piece);
            // Two channels stay the front two, also on a surround system.
            stream.connect_playback(Some(&order.device), Some(&buffer), flags | FlagSet::NO_REMIX_CHANNELS, None, None)
        };
        connected.map_err(|error| failed(error.to_string().unwrap_or_default()))?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match stream.get_state() {
                State::Ready => break,
                State::Failed | State::Terminated => return Err(BuildStreamError::DeviceNotAvailable),
                _ if Instant::now() > deadline => return Err(failed("the device did not answer").into()),
                _ => connection.turn(Duration::from_millis(50))?,
            }
        }
        Ok(Self { stream, connection, corked: true, began: Instant::now() })
    }

    /// Waits for the next work. `Err` is how the stream ended.
    fn turn(&mut self, order: &Order) -> Result<(), StreamError> {
        let playing = order.playing.load(Ordering::Acquire);
        if playing == self.corked {
            self.corked = !playing;
            let _ = if playing { self.stream.uncork(None) } else { self.stream.cork(None) };
        }
        let limit = Duration::from_millis(if playing { 50 } else { 5 });
        self.connection.turn(limit).map_err(|_| ended(false))?;
        match self.stream.get_state() {
            State::Ready => Ok(()),
            _ => Err(ended(self.connection.context.get_state() == ContextState::Ready)),
        }
    }

    fn now(&self) -> StreamInstant {
        let since = self.began.elapsed();
        // Not from zero: a capture is a little before its callback.
        StreamInstant::new(since.as_secs() as i64 + 10, since.subsec_nanos())
    }

    fn delay(&self) -> Duration {
        match self.stream.get_latency() {
            Ok(pulse::stream::Latency::Positive(time)) => Duration::from_micros(time.0.min(5_000_000)),
            _ => Duration::ZERO,
        }
    }
}

fn playback_buffer(length: u32, request: u32) -> BufferAttr {
    BufferAttr { maxlength: u32::MAX, tlength: length, prebuf: request, minreq: request, fragsize: u32::MAX }
}

impl DeviceTrait for Device {
    type SupportedInputConfigs = SupportedInputConfigs;
    type SupportedOutputConfigs = SupportedOutputConfigs;
    type Stream = Stream;

    fn name(&self) -> Result<String, DeviceNameError> {
        Ok(self.name.clone())
    }

    fn supported_input_configs(&self) -> Result<Self::SupportedInputConfigs, SupportedStreamConfigsError> {
        Ok(self.configs(true))
    }

    fn supported_output_configs(&self) -> Result<Self::SupportedOutputConfigs, SupportedStreamConfigsError> {
        Ok(self.configs(false))
    }

    fn default_input_config(&self) -> Result<SupportedStreamConfig, DefaultStreamConfigError> {
        self.config(true).ok_or(DefaultStreamConfigError::StreamTypeNotSupported)
    }

    fn default_output_config(&self) -> Result<SupportedStreamConfig, DefaultStreamConfigError> {
        self.config(false).ok_or(DefaultStreamConfigError::StreamTypeNotSupported)
    }

    fn build_input_stream_raw<D, E>(
        &self,
        config: &StreamConfig,
        sample_format: SampleFormat,
        mut data_callback: D,
        mut error_callback: E,
        _timeout: Option<Duration>,
    ) -> Result<Self::Stream, BuildStreamError>
    where
        D: FnMut(&Data, &InputCallbackInfo) + Send + 'static,
        E: FnMut(StreamError) + Send + 'static,
    {
        self.open(config, sample_format, true, move |order| {
            let mut open = match Open::new(&order, true) {
                Ok(open) => open,
                Err(error) => return drop(order.ready.send(Err(error))),
            };
            let _ = order.ready.send(Ok(()));
            let size = sample_format.sample_size();
            // Of whole eights, so that it is aligned for every sample format.
            let mut aligned: Vec<u64> = Vec::new();
            while !order.stop.load(Ordering::Acquire) {
                if let Err(error) = open.turn(&order) {
                    return error_callback(error);
                }
                loop {
                    let bytes = match open.stream.peek() {
                        Ok(PeekResult::Data(bytes)) => {
                            aligned.resize(bytes.len().div_ceil(8), 0);
                            // SAFETY: `aligned` has room for all of them.
                            unsafe {
                                std::ptr::copy_nonoverlapping(bytes.as_ptr(), aligned.as_mut_ptr().cast(), bytes.len())
                            };
                            bytes.len()
                        }
                        Ok(PeekResult::Hole(bytes)) => {
                            let bytes = bytes.min(order.piece as usize * 8);
                            aligned.clear();
                            aligned.resize(bytes.div_ceil(8), 0);
                            bytes
                        }
                        _ => break,
                    };
                    let _ = open.stream.discard();
                    let callback = open.now();
                    let capture = callback.sub(open.delay()).unwrap_or(callback);
                    // SAFETY: the memory holds this many samples, of any bits.
                    let data = unsafe { Data::from_parts(aligned.as_mut_ptr().cast(), bytes / size, sample_format) };
                    if open.corked || order.stop.load(Ordering::Acquire) {
                        continue;
                    }
                    data_callback(&data, &InputCallbackInfo { timestamp: InputStreamTimestamp { callback, capture } });
                }
            }
        })
    }

    fn build_output_stream_raw<D, E>(
        &self,
        config: &StreamConfig,
        sample_format: SampleFormat,
        mut data_callback: D,
        mut error_callback: E,
        _timeout: Option<Duration>,
    ) -> Result<Self::Stream, BuildStreamError>
    where
        D: FnMut(&mut Data, &OutputCallbackInfo) + Send + 'static,
        E: FnMut(StreamError) + Send + 'static,
    {
        self.open(config, sample_format, false, move |order| {
            let mut open = match Open::new(&order, false) {
                Ok(open) => open,
                Err(error) => return drop(order.ready.send(Err(error))),
            };
            let ran_out = Rc::new(std::cell::Cell::new(false));
            let seen = ran_out.clone();
            open.stream.set_underflow_callback(Some(Box::new(move || seen.set(true))));
            let _ = order.ready.send(Ok(()));
            let size = sample_format.sample_size();
            let piece = order.piece as usize;
            let mut length = order.piece * 4;
            let longest = order.spec.rate / 10 * order.spec.frame_size() as u32;
            let mut aligned: Vec<u64> = vec![0; piece.div_ceil(8)];
            while !order.stop.load(Ordering::Acquire) {
                if let Err(error) = open.turn(&order) {
                    return error_callback(error);
                }
                if ran_out.replace(false) && length < longest {
                    // This PC needs more time between two pieces than hoped.
                    length = (length + order.piece * 2).min(longest);
                    open.stream.set_buffer_attr(&playback_buffer(length, order.piece), |_| {});
                }
                // In pieces of the size that was asked for: a program that
                // makes sound for each callback then keeps an even pace.
                while !open.corked && open.stream.writable_size().is_some_and(|room| room >= piece) {
                    let callback = open.now();
                    let playback = callback.add(open.delay()).unwrap_or(callback);
                    // SAFETY: the memory holds this many samples, of any bits.
                    let mut data = unsafe { Data::from_parts(aligned.as_mut_ptr().cast(), piece / size, sample_format) };
                    data_callback(&mut data, &OutputCallbackInfo { timestamp: OutputStreamTimestamp { callback, playback } });
                    if open.stream.write_copy(data.bytes(), 0, SeekMode::Relative).is_err() {
                        break;
                    }
                }
            }
        })
    }
}

/// Stops, and is heard no more, when it is dropped.
pub struct Stream {
    playing: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl StreamTrait for Stream {
    fn play(&self) -> Result<(), PlayStreamError> {
        self.playing.store(true, Ordering::Release);
        Ok(())
    }

    fn pause(&self) -> Result<(), PauseStreamError> {
        self.playing.store(false, Ordering::Release);
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            if thread.thread().id() != std::thread::current().id() {
                let _ = thread.join();
            }
        }
    }
}
