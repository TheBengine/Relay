//! Event-driven WASAPI shared-mode streams. All COM objects stay on their owner
//! thread; unsupported devices/formats are rejected before CPAL fallback opens.
use crate::audio_wake::Event;
use std::{
    sync::{mpsc, Arc},
    thread::{self, JoinHandle},
};
use windows::{
    core::Result,
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::WAIT_OBJECT_0,
        Media::Audio::*,
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                StructuredStorage::PropVariantToStringAlloc, CLSCTX_ALL, COINIT_MULTITHREADED,
                STGM_READ,
            },
            Threading::{WaitForMultipleObjects, INFINITE},
        },
    },
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct PeriodInfo {
    pub engine_frames: u32,
    pub default_frames: u32,
    /// The smallest period the device offers, and the step between periods.
    pub min_frames: u32,
    pub fundamental_frames: u32,
    pub buffer_frames: u32,
    /// What the driver reports for the stream's own latency (100 ns units).
    pub stream_latency_hns: i64,
    pub sample_rate: u32,
    pub channels: u16,
}
impl PeriodInfo {
    pub(crate) fn period_ms(self) -> f32 {
        self.frames_ms(self.engine_frames)
    }
    pub(crate) fn frames_ms(self, frames: u32) -> f32 {
        frames as f32 * 1000.0 / self.sample_rate as f32
    }
    pub(crate) fn stream_latency_ms(self) -> f32 {
        self.stream_latency_hns as f32 / 10_000.0
    }
}
type CaptureCallback = Box<dyn FnMut(&[f32]) + Send>;
type RenderCallback = Box<dyn FnMut(&mut [f32]) + Send>;
enum Callback {
    Capture(CaptureCallback),
    Render(RenderCallback),
}
pub(crate) struct Stream {
    stop: Arc<Event>,
    play: Arc<Event>,
    worker: Option<JoinHandle<()>>,
    pub info: PeriodInfo,
}
impl Stream {
    pub(crate) fn input(
        name: String,
        rate: u32,
        channels: u16,
        callback: impl FnMut(&[f32]) + Send + 'static,
        error: impl FnMut(String) + Send + 'static,
    ) -> std::result::Result<Self, String> {
        Self::open(
            name,
            rate,
            channels,
            Callback::Capture(Box::new(callback)),
            Box::new(error),
            false,
        )
    }
    /// Like `input`, but asks for the smallest period that divides Relay's
    /// 10 ms processing block, when the device allows one (see
    /// `aligned_period`). Measured against `input` by the loopback test
    /// before calls use it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn input_aligned(
        name: String,
        rate: u32,
        channels: u16,
        callback: impl FnMut(&[f32]) + Send + 'static,
        error: impl FnMut(String) + Send + 'static,
    ) -> std::result::Result<Self, String> {
        Self::open(
            name,
            rate,
            channels,
            Callback::Capture(Box::new(callback)),
            Box::new(error),
            true,
        )
    }
    pub(crate) fn output(
        name: String,
        rate: u32,
        channels: u16,
        callback: impl FnMut(&mut [f32]) + Send + 'static,
        error: impl FnMut(String) + Send + 'static,
    ) -> std::result::Result<Self, String> {
        Self::open(
            name,
            rate,
            channels,
            Callback::Render(Box::new(callback)),
            Box::new(error),
            false,
        )
    }
    fn open(
        name: String,
        rate: u32,
        channels: u16,
        callback: Callback,
        mut error: Box<dyn FnMut(String) + Send>,
        align: bool,
    ) -> std::result::Result<Self, String> {
        let stop = Arc::new(Event::new(true).map_err(|e| e.to_string())?);
        let play = Arc::new(Event::new(true).map_err(|e| e.to_string())?);
        let worker_stop = stop.clone();
        let worker_play = play.clone();
        let (ready, receiver) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("relay-wasapi-shared".into())
            .spawn(move || {
                let _audio_priority = crate::thread_priority::AudioThreadGuard::new("Pro Audio");
                // COM lifetimes and acquired buffers are unwound on callback panic.
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(
                        &name,
                        rate,
                        channels,
                        callback,
                        align,
                        &worker_stop,
                        &worker_play,
                        &ready,
                    )
                }));
                match result {
                    Ok(Err(e)) => {
                        let text = format!("Windows audio: {e}");
                        if ready.try_send(Err(text.clone())).is_err() {
                            error(text);
                        }
                    }
                    Err(_) => {
                        let text = "Windows audio callback stopped unexpectedly".to_string();
                        if ready.try_send(Err(text.clone())).is_err() {
                            error(text);
                        }
                    }
                    _ => {}
                }
            })
            .map_err(|e| e.to_string())?;
        match receiver.recv() {
            Ok(Ok(info)) => Ok(Self {
                stop,
                play,
                worker: Some(worker),
                info,
            }),
            result => {
                stop.signal();
                let _ = worker.join();
                Err(result
                    .ok()
                    .and_then(|r| r.err())
                    .unwrap_or_else(|| "Windows audio initialization stopped".into()))
            }
        }
    }
    pub(crate) fn play(&self) -> std::result::Result<(), String> {
        self.play.signal();
        Ok(())
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.signal();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
struct Running<'a>(&'a IAudioClient3);
impl Drop for Running<'_> {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Stop();
        }
    }
}
struct CaptureLease<'a>(&'a IAudioCaptureClient, u32);
impl Drop for CaptureLease<'_> {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.ReleaseBuffer(self.1);
        }
    }
}
struct RenderLease<'a>(&'a IAudioRenderClient, u32);
impl Drop for RenderLease<'_> {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.ReleaseBuffer(self.1, 0);
        }
    }
}

fn period(min: u32, fundamental: u32, max: u32) -> Option<u32> {
    if min == 0 || fundamental == 0 || min > max {
        return None;
    }
    let value = min
        .checked_add(fundamental - 1)?
        .checked_div(fundamental)?
        .checked_mul(fundamental)?;
    (value <= max).then_some(value)
}
/// Relay processes microphone audio in 10 ms blocks. A capture period that
/// does not divide the block (7 ms, say) leaves a finished block waiting for
/// the next callback: period - gcd(period, block) at worst. The smallest
/// allowed period that divides the block has no such wait. The block is
/// 10 ms at the device's own rate (441 frames at 44.1 kHz): Relay's
/// resampler turns every 441 frames into exactly 480, so a 10 ms period
/// lines up after resampling too, behind the filter's constant delay.
fn aligned_period(rate: u32, min: u32, fundamental: u32, max: u32) -> Option<u32> {
    if rate % 100 != 0 || min == 0 || fundamental == 0 || min > max {
        return None;
    }
    let block = rate / 100;
    let mut candidate = period(min, fundamental, max)?;
    while candidate <= max.min(block) {
        if block % candidate == 0 {
            return Some(candidate);
        }
        candidate = candidate.checked_add(fundamental)?;
    }
    None
}
fn frames_to_samples(frames: u32, channels: u16) -> Option<usize> {
    let samples = (frames as usize).checked_mul(channels as usize)?;
    (frames > 0 && channels > 0 && samples <= 1_048_576).then_some(samples)
}
unsafe fn endpoint(name: &str, capture: bool) -> Result<IMMDevice> {
    let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let endpoints = enumerator.EnumAudioEndpoints(
        if capture { eCapture } else { eRender },
        DEVICE_STATE_ACTIVE,
    )?;
    let mut selected = None;
    for index in 0..endpoints.GetCount()? {
        let device = endpoints.Item(index)?;
        let value = device
            .OpenPropertyStore(STGM_READ)?
            .GetValue(&PKEY_Device_FriendlyName)?;
        let text = PropVariantToStringAlloc(&value)?;
        let friendly = text.to_string();
        CoTaskMemFree(Some(text.0.cast()));
        if friendly?.as_str() == name {
            // CPAL exposes a friendly name. Never choose a different endpoint
            // silently if two active devices have the same name.
            if selected.is_some() {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x80070057u32 as i32,
                )));
            }
            selected = Some(device);
        }
    }
    selected.ok_or_else(|| {
        windows::core::Error::from_hresult(windows::core::HRESULT(0x80070490u32 as i32))
    })
}
pub(crate) fn is_bluetooth(name: &str, capture: bool) -> bool {
    unsafe {
        let Ok(()) = CoInitializeEx(None, COINIT_MULTITHREADED).ok() else {
            return false;
        };
        let _com = Com;
        let read = || -> Result<bool> {
            let value = endpoint(name, capture)?
                .OpenPropertyStore(STGM_READ)?
                .GetValue(
                    &windows::Win32::Devices::FunctionDiscovery::PKEY_Device_EnumeratorName,
                )?;
            let text = PropVariantToStringAlloc(&value)?;
            let name = text.to_string();
            CoTaskMemFree(Some(text.0.cast()));
            Ok(crate::audio_settings::bluetooth_enumerator(&name?))
        };
        read().unwrap_or(false)
    }
}

fn invalid() -> windows::core::Error {
    windows::core::Error::from_hresult(windows::core::HRESULT(0x80070057u32 as i32))
}

fn run(
    name: &str,
    rate: u32,
    channels: u16,
    mut callback: Callback,
    align: bool,
    stop: &Event,
    play: &Event,
    ready: &mpsc::SyncSender<std::result::Result<PeriodInfo, String>>,
) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let _com = Com;
        let capture = matches!(callback, Callback::Capture(_));
        let device = endpoint(name, capture)?;
        let client: IAudioClient3 = device.Activate(CLSCTX_ALL, None)?;
        let format = client.GetMixFormat()?;
        // Mix-format storage belongs to COM and is freed on every exit path.
        struct Format(*mut WAVEFORMATEX);
        impl Drop for Format {
            fn drop(&mut self) {
                unsafe {
                    CoTaskMemFree(Some(self.0.cast()));
                }
            }
        }
        let owned = Format(format);
        let wave = &*owned.0;
        let float = if wave.wFormatTag == 3 {
            true
        } else if wave.wFormatTag == 0xfffe && wave.cbSize >= 22 {
            let extended = &*(format as *const WAVEFORMATEXTENSIBLE);
            let subtype = extended.SubFormat;
            subtype == windows::core::GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71)
        } else {
            false
        };
        if !float
            || wave.wBitsPerSample != 32
            || wave.nSamplesPerSec != rate
            || wave.nChannels != channels
            || wave.nBlockAlign != channels.checked_mul(4).ok_or_else(invalid)?
        {
            return Err(invalid());
        }
        let (mut default, mut fundamental, mut min, mut max) = (0, 0, 0, 0);
        client.GetSharedModeEnginePeriod(
            format,
            &mut default,
            &mut fundamental,
            &mut min,
            &mut max,
        )?;
        let selected = align
            .then(|| aligned_period(rate, min, fundamental, max))
            .flatten()
            .or_else(|| period(min, fundamental, max))
            .ok_or_else(invalid)?;
        let audio_event = Event::new(false)?;
        client.InitializeSharedAudioStream(
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            selected,
            format,
            None,
        )?;
        let frames = client.GetBufferSize()?;
        let samples = frames_to_samples(frames, channels).ok_or_else(invalid)?;
        client.SetEventHandle(audio_event.0)?;
        let info = PeriodInfo {
            engine_frames: selected,
            default_frames: default,
            min_frames: min,
            fundamental_frames: fundamental,
            buffer_frames: frames,
            // Diagnostic only: a driver that cannot say reports zero.
            stream_latency_hns: client.GetStreamLatency().unwrap_or(0),
            sample_rate: rate,
            channels,
        };
        let input: Option<IAudioCaptureClient> = if capture {
            Some(client.GetService()?)
        } else {
            None
        };
        let output: Option<IAudioRenderClient> = if capture {
            None
        } else {
            Some(client.GetService()?)
        };
        let silence = vec![0.0f32; samples];
        ready.send(Ok(info)).map_err(|_| invalid())?;
        if WaitForMultipleObjects(&[stop.0, play.0], false, INFINITE)
            != windows::Win32::Foundation::WAIT_EVENT(WAIT_OBJECT_0.0 + 1)
        {
            return Ok(());
        }
        if let Some(output) = &output {
            output.GetBuffer(frames)?;
            output.ReleaseBuffer(frames, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
        }
        client.Start()?;
        let _running = Running(&client);
        loop {
            let event = WaitForMultipleObjects(&[stop.0, audio_event.0], false, INFINITE);
            if event == WAIT_OBJECT_0 {
                return Ok(());
            }
            if event != windows::Win32::Foundation::WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
                return Err(windows::core::Error::from_win32());
            }
            match &mut callback {
                Callback::Capture(callback) => {
                    let input = input.as_ref().unwrap();
                    for _ in 0..32 {
                        if input.GetNextPacketSize()? == 0 {
                            break;
                        }
                        let (mut data, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
                        input.GetBuffer(&mut data, &mut count, &mut flags, None, None)?;
                        if count == 0 {
                            // AUDCLNT_S_BUFFER_EMPTY is a successful HRESULT.
                            break;
                        }
                        let lease = CaptureLease(input, count);
                        let count_samples = frames_to_samples(count, channels)
                            .filter(|n| *n <= silence.len())
                            .ok_or_else(invalid)?;
                        if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                            callback(&silence[..count_samples]);
                        } else if !data.is_null() {
                            callback(std::slice::from_raw_parts(
                                data.cast::<f32>(),
                                count_samples,
                            ));
                        } else {
                            return Err(invalid());
                        }
                        drop(lease);
                    }
                }
                Callback::Render(callback) => {
                    let output = output.as_ref().unwrap();
                    let available = frames
                        .checked_sub(client.GetCurrentPadding()?)
                        .ok_or_else(invalid)?;
                    if available == 0 {
                        continue;
                    }
                    let count = frames_to_samples(available, channels).ok_or_else(invalid)?;
                    let data = output.GetBuffer(available)?;
                    let _lease = RenderLease(output, available);
                    if data.is_null() {
                        return Err(invalid());
                    }
                    let output = std::slice::from_raw_parts_mut(data.cast::<f32>(), count);
                    output.fill(0.0);
                    callback(output);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aligned_period_is_the_smallest_allowed_divisor_of_the_10_ms_block() {
        // A 7 ms minimum with a 1 ms step can run at 8, 9 or 10 ms; only 10 divides.
        assert_eq!(aligned_period(48_000, 336, 48, 960), Some(480));
        // A 7 ms step can never reach a divisor of 10 ms.
        assert_eq!(aligned_period(48_000, 336, 336, 960), None);
        // Already aligned minimums stay as they are.
        assert_eq!(aligned_period(48_000, 120, 120, 960), Some(120));
        assert_eq!(aligned_period(48_000, 480, 480, 480), Some(480));
        // 3 ms in 0.5 ms steps: 3.33 ms (160 frames) divides 480.
        assert_eq!(aligned_period(48_000, 144, 16, 960), Some(160));
        // A Scarlett Solo at 44.1 kHz (7.007 ms minimum, step 1): 10 ms is 441 frames.
        assert_eq!(aligned_period(44_100, 309, 1, 441), Some(441));
        // 44.1 kHz in 3 ms steps cannot reach a divisor of 441 below its maximum.
        assert_eq!(aligned_period(44_100, 309, 3, 440), None);
        assert_eq!(aligned_period(22_050 + 1, 120, 1, 960), None, "no whole 10 ms block");
        // Invalid ranges are left to `period`.
        assert_eq!(aligned_period(48_000, 336, 48, 400), None);
        assert_eq!(aligned_period(48_000, 0, 48, 960), None);
        assert_eq!(aligned_period(48_000, 336, 0, 960), None);
        assert_eq!(aligned_period(48_000, 600, 48, 480), None);
    }

    #[test]
    fn engine_period_is_valid_aligned_and_minimal() {
        assert_eq!(period(120, 48, 960), Some(144));
        assert_eq!(period(128, 128, 512), Some(128));
        for invalid in [
            (0, 48, 960),
            (120, 0, 960),
            (128, 128, 64),
            (u32::MAX, 2, u32::MAX),
        ] {
            assert_eq!(period(invalid.0, invalid.1, invalid.2), None);
        }
        let info = PeriodInfo {
            engine_frames: 120,
            default_frames: 480,
            min_frames: 120,
            fundamental_frames: 120,
            buffer_frames: 240,
            stream_latency_hns: 25_000,
            sample_rate: 48000,
            channels: 2,
        };
        assert_eq!(info.period_ms(), 2.5);
        assert_eq!(info.frames_ms(info.default_frames), 10.0);
        assert_eq!(info.stream_latency_ms(), 2.5);
    }

    /// The Windows default endpoint's name, mix rate and channels.
    fn default_endpoint(capture: bool) -> (String, u32, u16) {
        named_endpoint(None, capture)
    }

    /// An endpoint by friendly name (the default when None): name, mix rate, channels.
    fn named_endpoint(name: Option<&str>, capture: bool) -> (String, u32, u16) {
        unsafe {
            // The thread may already be in an apartment (cpal lists devices there).
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let _com = initialised.then_some(Com);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let flow = if capture { eCapture } else { eRender };
            let device = match name {
                Some(name) => endpoint(name, capture).unwrap(),
                None => enumerator.GetDefaultAudioEndpoint(flow, eConsole).unwrap(),
            };
            let value = device
                .OpenPropertyStore(STGM_READ)
                .unwrap()
                .GetValue(&PKEY_Device_FriendlyName)
                .unwrap();
            let text = PropVariantToStringAlloc(&value).unwrap();
            let name = text.to_string().unwrap();
            CoTaskMemFree(Some(text.0.cast()));
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).unwrap();
            let format = client.GetMixFormat().unwrap();
            let (rate, channels) = ((*format).nSamplesPerSec, (*format).nChannels);
            CoTaskMemFree(Some(format.cast()));
            (name, rate, channels)
        }
    }

    /// What following a device change costs in audio on this PC, from the
    /// moment Windows notifies: listing the devices (as the app's enumeration
    /// thread does), closing the running microphone and speakers and opening
    /// the default ones again (as `change_voice_devices` does), until the new
    /// microphone delivers its first samples. Only callback times are kept.
    /// Ten rounds; prints median and worst. `RELAY_MEASURE_INPUT` /
    /// `RELAY_MEASURE_OUTPUT` pick devices by name. The app adds one 20 ms
    /// poll of the audio owner and two UI frames to this.
    #[test]
    #[ignore = "Opens the real default microphone and speakers; run by hand to measure the gap"]
    fn actual_device_follow_gap_on_the_default_microphone() {
        use std::{
            sync::Mutex,
            time::{Duration, Instant},
        };
        type Calls = Arc<Mutex<Vec<Instant>>>;
        let open = |calls: &Calls| {
            let input_name = std::env::var("RELAY_MEASURE_INPUT").ok();
            let output_name = std::env::var("RELAY_MEASURE_OUTPUT").ok();
            let (input, rate, channels) = named_endpoint(input_name.as_deref(), true);
            let (output, out_rate, out_channels) = named_endpoint(output_name.as_deref(), false);
            let record = calls.clone();
            let capture = Stream::input(input.clone(), rate, channels, move |_| {
                record.lock().unwrap().push(Instant::now());
            }, |error| panic!("{error}"))
            .unwrap();
            let render = Stream::output(output.clone(), out_rate, out_channels, |data| data.fill(0.0), |error| panic!("{error}")).unwrap();
            render.play().unwrap();
            capture.play().unwrap();
            (capture, render, input, output)
        };
        let (mut listing, mut reopening, mut gaps) = (Vec::new(), Vec::new(), Vec::new());
        let mut calls: Calls = Arc::default();
        let mut streams = Some(open(&calls));
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(500));
            let notified = Instant::now();
            // On a thread of its own, as the app lists devices.
            let devices = thread::spawn(crate::media::enumerate_audio_devices).join().unwrap().unwrap();
            let listed = Instant::now();
            assert!(devices.default_input.is_some());
            let last_old = *calls.lock().unwrap().last().expect("the old microphone ran");
            let fresh: Calls = Arc::default();
            drop(streams.take());
            streams = Some(open(&fresh));
            let until = Instant::now() + Duration::from_secs(2);
            let first_new = loop {
                if let Some(at) = fresh.lock().unwrap().first().copied() {
                    break at;
                }
                assert!(Instant::now() < until, "the new microphone delivered nothing");
                thread::sleep(Duration::from_millis(1));
            };
            let ms = |a: Instant, b: Instant| b.saturating_duration_since(a).as_secs_f64() * 1000.0;
            listing.push(ms(notified, listed));
            reopening.push(ms(listed, first_new));
            gaps.push(ms(last_old, first_new));
            calls = fresh;
        }
        let (_, _, input, output) = streams.take().unwrap();
        let summary = |values: &mut Vec<f64>| {
            values.sort_by(f64::total_cmp);
            (values[values.len() / 2], values[values.len() - 1])
        };
        let (list, list_max) = summary(&mut listing);
        let (reopen, reopen_max) = summary(&mut reopening);
        let (gap, gap_max) = summary(&mut gaps);
        println!("Device follow on \"{input}\" / \"{output}\", 10 rounds (median / worst, ms):");
        println!("  list devices {list:.1} / {list_max:.1}; close and reopen until the first new samples {reopen:.1} / {reopen_max:.1}");
        println!("  audio gap from the last old to the first new microphone samples {gap:.1} / {gap_max:.1}");
        println!("  all rounds, sorted (ms): {gaps:.1?}");
        assert!(gap < 500.0, "the median gap reached {gap:.1} ms");
    }

    /// Opens the default microphone, then the default speakers, for 3 s each
    /// and prints the period Windows negotiated and the callback interval
    /// actually seen. Audio is never stored: only callback times and sizes.
    /// `RELAY_MEASURE_INPUT` / `RELAY_MEASURE_OUTPUT` pick a device by name.
    #[test]
    #[ignore = "Opens the real default microphone and speakers; run by hand to measure timing"]
    fn actual_shared_streams_report_period_and_callback_interval() {
        use std::{
            sync::Mutex,
            time::{Duration, Instant},
        };
        for capture in [true, false] {
            let (mut name, rate, channels) = default_endpoint(capture);
            let variable = if capture { "RELAY_MEASURE_INPUT" } else { "RELAY_MEASURE_OUTPUT" };
            if let Ok(chosen) = std::env::var(variable) {
                name = chosen;
            }
            let calls: Arc<Mutex<Vec<(Instant, usize)>>> =
                Arc::new(Mutex::new(Vec::with_capacity(4096)));
            let record = calls.clone();
            let errors = Arc::new(Mutex::new(Vec::new()));
            let failures = errors.clone();
            let on_error = move |error: String| failures.lock().unwrap().push(error);
            let frames = move |samples: usize| samples / channels as usize;
            let stream = if capture {
                Stream::input(name.clone(), rate, channels, move |data| {
                    record.lock().unwrap().push((Instant::now(), frames(data.len())));
                }, on_error)
            } else {
                Stream::output(name.clone(), rate, channels, move |data| {
                    data.fill(0.0);
                    record.lock().unwrap().push((Instant::now(), frames(data.len())));
                }, on_error)
            }
            .unwrap();
            stream.play().unwrap();
            thread::sleep(Duration::from_secs(3));
            let info = stream.info;
            drop(stream);
            assert!(errors.lock().unwrap().is_empty(), "{:?}", errors.lock().unwrap());
            // Skip the start-up burst: the first half second.
            let calls = calls.lock().unwrap();
            let start = calls[0].0 + Duration::from_millis(500);
            let steady: Vec<_> = calls.iter().filter(|(at, _)| *at >= start).collect();
            let mut gaps: Vec<f64> = steady
                .windows(2)
                .map(|pair| (pair[1].0 - pair[0].0).as_secs_f64() * 1000.0)
                .collect();
            gaps.sort_by(f64::total_cmp);
            let span = (steady.last().unwrap().0 - steady[0].0).as_secs_f64() * 1000.0;
            let delivered: usize = steady.iter().skip(1).map(|(_, n)| n).sum();
            let sizes = (
                steady.iter().map(|(_, n)| *n).min().unwrap(),
                steady.iter().map(|(_, n)| *n).max().unwrap(),
            );
            let at = |q: f64| gaps[((gaps.len() - 1) as f64 * q).round() as usize];
            println!(
                "{} \"{name}\": {rate} Hz, {channels} ch; negotiated {:.3} ms ({} frames), \
                 default {:.3} ms, minimum {:.3} ms, step {:.3} ms, buffer {:.3} ms, \
                 driver stream latency {:.3} ms",
                if capture { "capture" } else { "render" },
                info.period_ms(),
                info.engine_frames,
                info.frames_ms(info.default_frames),
                info.frames_ms(info.min_frames),
                info.frames_ms(info.fundamental_frames),
                info.frames_ms(info.buffer_frames),
                info.stream_latency_ms(),
            );
            println!(
                "  {} callbacks in {span:.0} ms: interval mean {:.3} ms, median {:.3}, \
                 p95 {:.3}, max {:.3}, min {:.3}; {sizes:?} frames per callback; \
                 {:.3} ms of audio per ms",
                steady.len(),
                span / gaps.len() as f64,
                at(0.5),
                at(0.95),
                gaps[gaps.len() - 1],
                gaps[0],
                delivered as f64 * 1000.0 / rate as f64 / span,
            );
            assert!(steady.len() > 50);
        }
    }
    /// Plays a short click every 250 ms on the default speakers and listens
    /// for it on the default microphone, once with today's capture period and
    /// once with the period aligned to the 10 ms block. For each click it
    /// measures the time from writing it to the speakers until the microphone
    /// callback that completes the 10 ms block holding it, the moment Relay's
    /// capture can start processing it. The speaker side is the same in both
    /// runs, so the difference between the two medians is what the aligned
    /// period gains or costs on this PC. Put the microphone near the speakers,
    /// or connect line out to line in; keep the volume moderate.
    /// `RELAY_MEASURE_INPUT` / `RELAY_MEASURE_OUTPUT` pick devices by name.
    #[test]
    #[ignore = "Plays clicks on the real speakers and records the real microphone; run by hand"]
    fn loopback_compares_todays_and_aligned_capture_periods() {
        use std::{
            sync::Mutex,
            time::{Duration, Instant},
        };
        const CLICKS: usize = 40;
        let (mut output_name, output_rate, output_channels) = default_endpoint(false);
        let (mut input_name, input_rate, input_channels) = default_endpoint(true);
        if let Ok(chosen) = std::env::var("RELAY_MEASURE_OUTPUT") {
            (output_name, _, _) = named_endpoint(Some(&chosen), false);
        }
        if let Ok(chosen) = std::env::var("RELAY_MEASURE_INPUT") {
            (input_name, _, _) = named_endpoint(Some(&chosen), true);
        }
        let block = input_rate as u64 / 100;
        let mut periods = Vec::new();
        for aligned in [false, true] {
            // Speaker side: a 1 ms, 2 kHz burst every 250 ms; remember when each was written.
            let written: Arc<Mutex<Vec<Instant>>> = Arc::new(Mutex::new(Vec::new()));
            let write_log = written.clone();
            let mut position = 0u64;
            let spacing = u64::from(output_rate) / 4;
            let burst = u64::from(output_rate) / 1000;
            let output = Stream::output(
                output_name.clone(),
                output_rate,
                output_channels,
                move |data| {
                    let now = Instant::now();
                    for (frame, samples) in data.chunks_mut(output_channels as usize).enumerate() {
                        let at = position + frame as u64;
                        let into = at % spacing;
                        // Leave the first second quiet to learn the room's noise.
                        if at >= u64::from(output_rate) && into < burst {
                            if into == 0 {
                                let offset = frame as f64 / f64::from(output_rate);
                                write_log
                                    .lock()
                                    .unwrap()
                                    .push(now + Duration::from_secs_f64(offset));
                            }
                            let t = into as f32 / output_rate as f32;
                            let value = 0.3 * (2.0 * std::f32::consts::PI * 2000.0 * t).sin();
                            samples.fill(value);
                        }
                    }
                    position += (data.len() / output_channels as usize) as u64;
                },
                |error| panic!("speakers: {error}"),
            )
            .unwrap();
            // Microphone side: find each click's first sample, then the callback
            // that completes the 10 ms block holding it.
            let heard: Arc<Mutex<Vec<Instant>>> = Arc::new(Mutex::new(Vec::new()));
            let heard_log = heard.clone();
            let mut frames = 0u64;
            let mut noise_peak = 0.0f32;
            let mut quiet_until = 0u64;
            let mut waiting: Vec<u64> = Vec::new();
            let callback = move |data: &[f32]| {
                let now = Instant::now();
                for (frame, samples) in data.chunks(input_channels as usize).enumerate() {
                    let at = frames + frame as u64;
                    let level = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
                    if at < u64::from(input_rate) * 9 / 10 {
                        noise_peak = noise_peak.max(level);
                    } else if at >= quiet_until && level > (4.0 * noise_peak).max(0.01) {
                        waiting.push(at / block);
                        quiet_until = at + u64::from(input_rate) / 8;
                    }
                }
                frames += (data.len() / input_channels as usize) as u64;
                waiting.retain(|&index| {
                    let complete = (index + 1) * block <= frames;
                    if complete {
                        heard_log.lock().unwrap().push(now);
                    }
                    !complete
                });
            };
            let failed = |error: String| panic!("microphone: {error}");
            let input = if aligned {
                Stream::input_aligned(input_name.clone(), input_rate, input_channels, callback, failed)
            } else {
                Stream::input(input_name.clone(), input_rate, input_channels, callback, failed)
            }
            .unwrap();
            let period = input.info.engine_frames;
            if aligned && periods.first() == Some(&period) {
                println!(
                    "\"{input_name}\": no aligned period differs from today's {:.3} ms; nothing to compare",
                    input.info.period_ms()
                );
                break;
            }
            periods.push(period);
            input.play().unwrap();
            output.play().unwrap();
            thread::sleep(Duration::from_millis(1000 + 250 * CLICKS as u64 + 500));
            drop(output);
            drop(input);
            let written = written.lock().unwrap();
            let heard = heard.lock().unwrap();
            let mut delays: Vec<f64> = heard
                .iter()
                .filter_map(|&at| {
                    let click = written.iter().rev().find(|&&w| w <= at)?;
                    let ms = at.duration_since(*click).as_secs_f64() * 1000.0;
                    (ms < 200.0).then_some(ms)
                })
                .collect();
            delays.sort_by(f64::total_cmp);
            assert!(
                delays.len() >= CLICKS / 2,
                "heard {} of {} clicks: put the microphone near the speakers and raise the volume",
                delays.len(),
                written.len()
            );
            let at = |q: f64| delays[((delays.len() - 1) as f64 * q).round() as usize];
            println!(
                "{} capture period {:.3} ms on \"{input_name}\" ({input_rate} Hz), speakers \"{output_name}\" ({output_rate} Hz): \
                 click to completed 10 ms block median {:.2} ms, p95 {:.2} ms, min {:.2}, max {:.2} ({} clicks)",
                if aligned { "Aligned" } else { "Today's" },
                f64::from(period) * 1000.0 / f64::from(input_rate),
                at(0.5),
                at(0.95),
                delays[0],
                delays[delays.len() - 1],
                delays.len(),
            );
        }
    }

    #[test]
    fn untrusted_driver_sizes_are_bounded_before_slices_or_allocations() {
        assert_eq!(frames_to_samples(480, 2), Some(960));
        assert_eq!(frames_to_samples(u32::MAX, u16::MAX), None);
        assert_eq!(frames_to_samples(480, 0), None);
        assert_eq!(frames_to_samples(0, 2), None);
    }

    #[test]
    fn rejected_native_endpoint_returns_to_fallback_without_a_runtime_error() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let called = Arc::new(AtomicBool::new(false));
        let report = called.clone();
        let result = Stream::input(
            "Relay-owned-missing-endpoint-736d45ab".into(),
            48000,
            2,
            |_| panic!("A rejected endpoint must never capture"),
            move |_| {
                report.store(true, Ordering::Release);
            },
        );
        assert!(result.is_err());
        assert!(!called.load(Ordering::Acquire));
    }

    #[test]
    #[ignore = "Explicit synthetic silent render acceptance; never opens a microphone"]
    fn actual_shared_output_reports_negotiated_period_and_stops() {
        use std::{
            sync::atomic::{AtomicU64, Ordering},
            time::{Duration, Instant},
        };
        let (name, rate, channels) = unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let _com = Com;
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .unwrap();
            let value = device
                .OpenPropertyStore(STGM_READ)
                .unwrap()
                .GetValue(&PKEY_Device_FriendlyName)
                .unwrap();
            let text = PropVariantToStringAlloc(&value).unwrap();
            let name = text.to_string().unwrap();
            CoTaskMemFree(Some(text.0.cast()));
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).unwrap();
            let format = client.GetMixFormat().unwrap();
            let rate = (*format).nSamplesPerSec;
            let channels = (*format).nChannels;
            CoTaskMemFree(Some(format.cast()));
            (name, rate, channels)
        };
        let callbacks = Arc::new(AtomicU64::new(0));
        let rendered = callbacks.clone();
        let failures = Arc::new(std::sync::Mutex::new(Vec::new()));
        let errors = failures.clone();
        let stream = Stream::output(
            name,
            rate,
            channels,
            move |output| {
                output.fill(0.0);
                rendered.fetch_add(1, Ordering::Relaxed);
            },
            move |error| errors.lock().unwrap().push(error),
        )
        .unwrap();
        assert!(stream.info.engine_frames <= stream.info.default_frames);
        println!("WASAPI shared output: negotiated={:.3}ms, default={}frames, actual-buffer={}frames, sample-rate={}, channels={}", stream.info.period_ms(), stream.info.default_frames, stream.info.buffer_frames, stream.info.sample_rate, stream.info.channels);
        stream.play().unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while callbacks.load(Ordering::Acquire) < 3 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(callbacks.load(Ordering::Acquire) >= 3);
        drop(stream);
        assert!(failures.lock().unwrap().is_empty());
        let count = callbacks.load(Ordering::Acquire);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(callbacks.load(Ordering::Acquire), count);
    }
}
