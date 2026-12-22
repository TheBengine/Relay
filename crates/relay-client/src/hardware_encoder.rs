//! Windows hardware H.264 transforms, opened only by an explicit video publication.
//! Native encoders accept shared D3D11 textures with bounded CPU input as fallback.
use crate::capture::valid_video_dimensions;
use std::{collections::VecDeque, mem::ManuallyDrop, ptr};
use windows::{
    core::{Interface, VARIANT},
    Win32::{Media::MediaFoundation::*, System::Com::*},
};

const MAX_ACCESS_UNIT: usize = 4 * 1024 * 1024;
pub struct AccessUnit {
    pub bytes: Vec<u8>,
    pub timestamp_us: i64,
    pub key: bool,
}
struct PendingFrame {
    bytes: Vec<u8>,
    timestamp_us: i64,
}
struct Foundation;
impl Foundation {
    fn start() -> Result<Self, String> {
        // Each encoder stays on its creating audio/video owner thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| format!("Initialize encoder COM: {e}"))?;
            if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(format!("Initialize Media Foundation: {error}"));
            }
        }
        Ok(Self)
    }
}
impl Drop for Foundation {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}
#[derive(Default)]
struct OutputBuffer(MFT_OUTPUT_DATA_BUFFER);
impl Drop for OutputBuffer {
    fn drop(&mut self) {
        // COM replaces these owning fields; Windows bindings intentionally use
        // ManuallyDrop because their raw ABI structure has no implicit destructor.
        unsafe {
            drop(ManuallyDrop::take(&mut self.0.pSample));
            drop(ManuallyDrop::take(&mut self.0.pEvents));
        }
    }
}
// Do not treat a paused/static source as a blocked driver. Only count
// continuous input without output, including overwritten pending frames.
#[derive(Default)]
struct OutputWatch {
    waiting: Option<(std::time::Instant, std::time::Instant)>,
}
impl OutputWatch {
    fn submitted(&mut self, now: std::time::Instant) {
        use std::time::Duration;
        let (start, last) = self.waiting.get_or_insert((now, now));
        if now.duration_since(*last) > Duration::from_millis(750) {
            *start = now;
        }
        *last = now;
    }
    fn check(&mut self, now: std::time::Instant, output: bool) -> Result<(), String> {
        if output {
            self.waiting = None;
        } else if let Some((first, last)) = self.waiting {
            if last.duration_since(first) >= std::time::Duration::from_millis(1500)
                && now.duration_since(last) < std::time::Duration::from_millis(750)
            {
                return Err("Hardware H.264 stalled for 1.5 s with continuous input".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vendor {
    Nvidia,
    Amd,
}

impl Vendor {
    fn from_adapter(id: u32, software: bool) -> Option<Self> {
        match (id, software) {
            (0x10de, false) => Some(Self::Nvidia),
            (0x1002, false) => Some(Self::Amd),
            _ => None,
        }
    }
}

struct Native {
    handle: std::ptr::NonNull<std::ffi::c_void>,
    vendor: Vendor,
}
type Handle = *mut std::ffi::c_void;
extern "C" {
    fn relay_nv_create(adapter: Handle, w: i32, h: i32, fps: i32, bps: i32) -> Handle;
    fn relay_nv_destroy(e: Handle);
    fn relay_nv_key(e: Handle);
    fn relay_nv_rate(e: Handle, bps: i32) -> i32;
    fn relay_nv_send(e: Handle, src: *const u8, len: usize, pts: i64) -> i32;
    fn relay_nv_texture(e: Handle, texture: Handle, pts: i64, pixels: *mut u8,
        bytes: usize, width: u32, height: u32) -> i32;
    fn relay_nv_poll(e: Handle, ptr: *mut *const u8, pts: *mut i64) -> i32;
    fn relay_amf_create(adapter: Handle, w: i32, h: i32, fps: i32, bps: i32) -> Handle;
    fn relay_amf_destroy(e: Handle);
    fn relay_amf_key(e: Handle);
    fn relay_amf_rate(e: Handle, bps: i32) -> i32;
    fn relay_amf_send(
        e: Handle,
        src: *const u8,
        len: usize,
        w: i32,
        h: i32,
        rgba: bool,
        pts: i64,
    ) -> i32;
    fn relay_amf_texture(e: Handle, texture: Handle, pts: i64, pixels: *mut u8,
        bytes: usize, width: u32, height: u32) -> i32;
    fn relay_amf_poll(e: Handle, ptr: *mut *const u8, pts: *mut i64) -> i32;
}

// Try real sessions, not just vendor IDs. A device may lack AVC support,
// have an old driver, or have exhausted its concurrent session allowance.
fn select_gpu<T, R>(
    candidates: impl IntoIterator<Item = (u32, bool, T)>,
    mut open: impl FnMut(Vendor, T) -> Option<R>,
) -> Option<R> {
    candidates
        .into_iter()
        .find_map(|(id, software, device)| open(Vendor::from_adapter(id, software)?, device))
}

impl Native {
    fn open(w: u32, h: u32, fps: u32, bps: u32) -> Option<(Self, String)> {
        use windows::Win32::Graphics::Dxgi::*;
        // DXGI ranks high-performance adapters first. On older Windows,
        // preserve the system order rather than guessing from video memory.
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
        let preference = factory.cast::<IDXGIFactory6>().ok();
        let candidates = (0..64)
            .map_while(|i| unsafe {
                match &preference {
                    Some(f) => f.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                        i,
                        DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                    ),
                    None => factory.EnumAdapters1(i),
                }
                .ok()
            })
            .filter_map(|adapter| {
                let desc = unsafe { adapter.GetDesc1() }.ok()?;
                Some((
                    desc.VendorId,
                    desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0,
                    (adapter, desc),
                ))
            });
        select_gpu(candidates, |vendor, (adapter, desc)| {
            // The borrowed DXGI pointer outlives creation. The native session
            // retains its own D3D11 device until the encoder has been released.
            let (create, label) = match vendor {
                Vendor::Nvidia => (
                    relay_nv_create as unsafe extern "C" fn(Handle, i32, i32, i32, i32) -> Handle,
                    "NVENC",
                ),
                Vendor::Amd => (
                    relay_amf_create as unsafe extern "C" fn(Handle, i32, i32, i32, i32) -> Handle,
                    "AMD AMF",
                ),
            };
            let handle = std::ptr::NonNull::new(unsafe {
                create(adapter.as_raw(), w as i32, h as i32, fps as i32, bps as i32)
            })?;
            let end = desc
                .Description
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(desc.Description.len());
            let model = String::from_utf16_lossy(&desc.Description[..end]);
            Some((
                Self { vendor, handle },
                format!("{label} ({})", model.trim()),
            ))
        })
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        unsafe {
            match self.vendor {
                Vendor::Nvidia => relay_nv_destroy(self.handle.as_ptr()),
                Vendor::Amd => relay_amf_destroy(self.handle.as_ptr()),
            }
        }
    }
}
enum Backend {
    Native(Native),
    Windows(MediaFoundationEncoder),
}

#[derive(Default)]
struct Timing {
    pending: VecDeque<(i64, std::time::Instant)>,
    recent: VecDeque<(std::time::Instant, f32)>,
}
impl Timing {
    fn submit(&mut self, pts: i64, now: std::time::Instant) {
        if self.pending.len() >= 64 {
            self.pending.pop_front();
        }
        self.pending.push_back((pts, now));
    }
    fn complete(&mut self, pts: i64, now: std::time::Instant) {
        let Some(index) = self.pending.iter().position(|(id, _)| *id == pts) else {
            return;
        };
        let (_, start) = self.pending.remove(index).unwrap();
        if self.recent.len() >= 120 {
            self.recent.pop_front();
        }
        self.recent.push_back((
            now,
            now.saturating_duration_since(start).as_secs_f32() * 1000.,
        ));
    }
    fn mean_ms(&self, now: std::time::Instant) -> Option<f32> {
        let mut count = 0;
        let mut total = 0.;
        for &(at, value) in self.recent.iter().rev() {
            if now.saturating_duration_since(at) > std::time::Duration::from_secs(2) {
                break;
            }
            count += 1;
            total += value;
        }
        (count > 0).then(|| total / count as f32)
    }
}

pub struct HardwareEncoder {
    timing: Timing,
    backend: Backend,
    watch: OutputWatch,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    configured_bitrate: u32,
    rate_error: bool,
}
impl HardwareEncoder {
    pub fn new(width: u32, height: u32, fps: u32, bitrate: u32) -> Result<Self, String> {
        if width < 2
            || height < 2
            || !valid_video_dimensions(width, height)
            || (width | height) & 1 != 0
            || !matches!(fps, 15 | 24 | 30 | 60)
        {
            return Err("Hardware H.264 requires an even, bounded video resolution".into());
        }
        let bitrate = bitrate.clamp(100_000, 32_000_000);
        // No driver installation or external executable. If the driver cannot
        // supply an AVC session, retain the previous Windows path.
        let (backend, name) = if let Some((gpu, name)) = Native::open(width, height, fps, bitrate) {
            (Backend::Native(gpu), name)
        } else {
            let mf = MediaFoundationEncoder::new(width, height, fps, bitrate)?;
            let name = mf.name.clone();
            (Backend::Windows(mf), name)
        };
        Ok(Self {
            backend,
            name,
            width,
            height,
            fps,
            configured_bitrate: bitrate,
            rate_error: false,
            watch: OutputWatch::default(),
            timing: Timing::default(),
        })
    }
    pub fn latency_ms(&self) -> Option<f32> {
        self.timing.mean_ms(std::time::Instant::now())
    }
    fn observe_input(&mut self, pts: i64) {
        let now = std::time::Instant::now();
        self.watch.submitted(now);
        self.timing.submit(pts, now);
    }
    pub fn accepts_texture(&self) -> bool {
        matches!(self.backend, Backend::Native(_))
    }

    pub fn submit_texture(
        &mut self,
        frame: &crate::graphics_capture::GpuFrame,
        pts: i64,
        preview: Option<&mut eframe::egui::ColorImage>,
    ) -> Result<bool, String> {
        use std::sync::atomic::Ordering;
        if frame.disabled.load(Ordering::Acquire) {
            return Ok(false);
        }
        let Backend::Native(native) = &self.backend else {
            frame.disabled.store(true, Ordering::Release);
            return Ok(false);
        };
        let submit = match native.vendor {
            Vendor::Amd => relay_amf_texture,
            Vendor::Nvidia => relay_nv_texture,
        };
        let (pixels, bytes, w, h) = match preview {
            Some(image) => {
                let [w, h] = image.size;
                let data = image.as_raw_mut();
                (data.as_mut_ptr(), data.len(), w as u32, h as u32)
            }
            None => (ptr::null_mut(), 0, 0, 0),
        };
        // No pointers escape the call. The encoder owns its own NV12 surface.
        match unsafe { submit(native.handle.as_ptr(), frame.texture.as_raw(), pts, pixels, bytes, w, h) } {
            0 => {
                self.observe_input(pts);
                Ok(true)
            }
            1 => {
                // The bounded NVENC queue is full. Still count the frame as
                // input: otherwise a driver that stops answering is never seen
                // as stalled, and the share stays frozen instead of recovering.
                self.watch.submitted(std::time::Instant::now());
                Ok(false)
            }
            2 => {
                // Incompatible devices, unsupported scaling or unavailable shared resources.
                // Resume the same WGC session with CPU staging on its next frame.
                frame.disabled.store(true, Ordering::Release);
                Ok(false)
            }
            _ => Err("Hardware texture encoding failed".into()),
        }
    }

    pub fn gpu_conversion(&self) -> bool {
        matches!(&self.backend, Backend::Native(n) if n.vendor==Vendor::Amd)
    }
    pub fn request_keyframe(&self) {
        match &self.backend {
            Backend::Native(n) => unsafe {
                match n.vendor {
                    Vendor::Nvidia => relay_nv_key(n.handle.as_ptr()),
                    Vendor::Amd => relay_amf_key(n.handle.as_ptr()),
                }
            },
            Backend::Windows(m) => m.request_keyframe(),
        }
    }
    pub fn set_bitrate(&mut self, rate: u64) {
        let rate = rate.clamp(100_000, 32_000_000) as u32;
        match &mut self.backend {
            Backend::Windows(m) => m.set_bitrate(rate.into()),
            Backend::Native(n) if self.configured_bitrate != rate => {
                let set = match n.vendor {
                    Vendor::Nvidia => relay_nv_rate,
                    Vendor::Amd => relay_amf_rate,
                };
                self.rate_error |= unsafe { set(n.handle.as_ptr(), rate as i32) } != 0;
                self.configured_bitrate = rate;
            }
            _ => {}
        }
    }
    pub fn submit_nv12(&mut self, data: Vec<u8>, pts: i64) -> Result<(), String> {
        if self.gpu_conversion() {
            return self.submit_amf(&data, self.width, self.height, false, pts);
        }
        self.observe_input(pts);
        match &mut self.backend {
            Backend::Windows(m) => m.submit_nv12(data, pts),
            Backend::Native(n) if n.vendor == Vendor::Nvidia => {
                // C++ copies into a private, bounded texture ring before returning.
                match unsafe { relay_nv_send(n.handle.as_ptr(), data.as_ptr(), data.len(), pts) } {
                    0 | 1 => Ok(()),
                    _ => Err("NVENC input failed".into()),
                }
            }
            _ => unreachable!("AMF handled before NV12 submission"),
        }
    }
    pub fn submit_amf(
        &mut self,
        data: &[u8],
        w: u32,
        h: u32,
        rgba: bool,
        pts: i64,
    ) -> Result<(), String> {
        self.observe_input(pts);
        let Backend::Native(Native {
            handle,
            vendor: Vendor::Amd,
        }) = &self.backend
        else {
            return Err("No AMF encoder".into());
        };
        // The native side validates length and copies before returning.
        if unsafe {
            relay_amf_send(
                handle.as_ptr(),
                data.as_ptr(),
                data.len(),
                w as i32,
                h as i32,
                rgba,
                pts,
            )
        } != 0
        {
            return Err("AMD AMF input failed".into());
        }
        Ok(())
    }
    pub fn poll(&mut self) -> Result<Vec<AccessUnit>, String> {
        if self.rate_error {
            return Err("Hardware H.264 rate adjustment failed".into());
        }
        let output = match &mut self.backend {
            Backend::Windows(m) => m.poll()?,
            Backend::Native(n) => {
                let poll = match n.vendor {
                    Vendor::Nvidia => relay_nv_poll,
                    Vendor::Amd => relay_amf_poll,
                };
                let mut out = Vec::new();
                for _ in 0..8 {
                    let mut data = ptr::null();
                    let mut timestamp_us = 0;
                    let len = unsafe { poll(n.handle.as_ptr(), &mut data, &mut timestamp_us) };
                    if len == 0 {
                        break;
                    }
                    if len < 0 || data.is_null() || len as usize > MAX_ACCESS_UNIT {
                        return Err("Hardware H.264 output failed".into());
                    }
                    // The native buffer stays alive until the next call on this encoder.
                    let bytes = annex_b(
                        unsafe { std::slice::from_raw_parts(data, len as usize) }.to_vec(),
                    )?;
                    out.push(AccessUnit {
                        key: has_idr(&bytes),
                        bytes,
                        timestamp_us,
                    });
                }
                out
            }
        };
        let now = std::time::Instant::now();
        self.watch.check(now, !output.is_empty())?;
        for unit in &output {
            self.timing.complete(unit.timestamp_us, now);
        }
        Ok(output)
    }
}

pub struct MediaFoundationEncoder {
    transform: IMFTransform,
    events: IMFMediaEventGenerator,
    activate: IMFActivate,
    codec: Option<ICodecAPI>,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    configured_bitrate: u32,
    need_input: u32,
    pending: Option<PendingFrame>,
    ready: VecDeque<AccessUnit>,
    // Drop COM objects before uninitializing their apartment and MF reference.
    _foundation: Foundation,
}
impl MediaFoundationEncoder {
    pub fn new(width: u32, height: u32, fps: u32, bitrate: u32) -> Result<Self, String> {
        let foundation = Foundation::start()?;
        let mut raw = ptr::null_mut();
        let mut count = 0;
        let output = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_H264,
        };
        unsafe {
            MFTEnumEx(
                MFT_CATEGORY_VIDEO_ENCODER,
                MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
                None,
                Some(&output),
                &mut raw,
                &mut count,
            )
        }
        .map_err(|e| format!("Find hardware H.264 encoder: {e}"))?;
        let mut candidates = Vec::new();
        if !raw.is_null() {
            unsafe {
                for entry in std::slice::from_raw_parts_mut(raw, count as usize) {
                    if let Some(activate) = entry.take() {
                        candidates.push(activate);
                    }
                }
                CoTaskMemFree(Some(raw as _));
            }
        }
        let mut last_error = "No hardware H.264 encoder is installed".to_string();
        for activate in candidates {
            match Self::open(&activate, width, height, fps, bitrate) {
                Ok((transform, events, codec, name)) => {
                    return Ok(Self {
                        transform,
                        events,
                        activate,
                        codec,
                        name,
                        width,
                        height,
                        fps,
                        configured_bitrate: bitrate.clamp(100_000, 32_000_000),
                        need_input: 0,
                        pending: None,
                        ready: VecDeque::new(),
                        _foundation: foundation,
                    })
                }
                Err(error) => {
                    last_error = error;
                    unsafe {
                        let _ = activate.ShutdownObject();
                    }
                }
            }
        }
        Err(last_error)
    }
    fn open(
        activate: &IMFActivate,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
    ) -> Result<
        (
            IMFTransform,
            IMFMediaEventGenerator,
            Option<ICodecAPI>,
            String,
        ),
        String,
    > {
        unsafe {
            let transform: IMFTransform = activate
                .ActivateObject()
                .map_err(|e| format!("Activate hardware encoder: {e}"))?;
            let attributes = transform
                .GetAttributes()
                .map_err(|e| format!("Read encoder attributes: {e}"))?;
            attributes
                .SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)
                .map_err(|e| format!("Enable asynchronous hardware encoder: {e}"))?;
            let _ = attributes.SetUINT32(&MF_LOW_LATENCY, 1);
            let codec: Option<ICodecAPI> = transform.cast().ok();
            if let Some(codec) = &codec {
                let _ = codec.SetValue(&CODECAPI_AVEncCommonRealTime, &VARIANT::from(true));
                let _ = codec.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
                let _ = codec.SetValue(
                    &CODECAPI_AVEncMPVDefaultBPictureCount,
                    &VARIANT::from(0_u32),
                );
            }
            let output = media_type(MFVideoFormat_H264, width, height, fps)?;
            output
                .SetUINT32(&MF_MT_AVG_BITRATE, bitrate.clamp(100_000, 32_000_000))
                .map_err(|e| format!("Set video bitrate: {e}"))?;
            output
                .SetUINT32(&MF_MT_MPEG2_PROFILE, 66)
                .map_err(|e| format!("Set H.264 profile: {e}"))?;
            transform
                .SetOutputType(0, &output, 0)
                .map_err(|e| format!("Set hardware H.264 output: {e}"))?;
            let input = media_type(MFVideoFormat_NV12, width, height, fps)?;
            transform
                .SetInputType(0, &input, 0)
                .map_err(|e| format!("Set hardware NV12 input: {e}"))?;
            let events: IMFMediaEventGenerator = transform
                .cast()
                .map_err(|e| format!("Open hardware encoder events: {e}"))?;
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .map_err(|e| format!("Prepare hardware encoder: {e}"))?;
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                .map_err(|e| format!("Start hardware encoder: {e}"))?;
            let mut text = windows::core::PWSTR::null();
            let mut length = 0;
            let name = if activate
                .GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut text, &mut length)
                .is_ok()
            {
                let name = text.to_string().unwrap_or_else(|_| "Hardware H.264".into());
                CoTaskMemFree(Some(text.0 as _));
                name
            } else {
                "Hardware H.264".into()
            };
            Ok((transform, events, codec, name))
        }
    }
    /// Keeps at most the newest unsubmitted frame; driver backpressure cannot grow RAM.
    pub fn submit_nv12(&mut self, bytes: Vec<u8>, timestamp_us: i64) -> Result<(), String> {
        if bytes.len() != self.width as usize * self.height as usize * 3 / 2 || timestamp_us < 0 {
            return Err("Invalid NV12 frame".into());
        }
        self.pending = Some(PendingFrame {
            bytes,
            timestamp_us,
        });
        self.pump()
    }
    pub fn poll(&mut self) -> Result<Vec<AccessUnit>, String> {
        self.pump()?;
        Ok(self.ready.drain(..).collect())
    }
    pub fn request_keyframe(&self) {
        if let Some(codec) = &self.codec {
            unsafe {
                let _ = codec.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(true));
            }
        }
    }
    pub fn set_bitrate(&mut self, bitrate: u64) {
        let bitrate = bitrate.clamp(100_000, 32_000_000) as u32;
        if self.configured_bitrate == bitrate {
            return;
        }
        if let Some(codec) = &self.codec {
            unsafe {
                if codec
                    .SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(bitrate))
                    .is_ok()
                {
                    self.configured_bitrate = bitrate;
                }
            }
        }
    }
    fn pump(&mut self) -> Result<(), String> {
        // Poll only a bounded event batch; no GetEvent call waits for the driver.
        for _ in 0..32 {
            let event = match unsafe { self.events.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
                Ok(event) => event,
                Err(error) if error.code() == MF_E_NO_EVENTS_AVAILABLE => break,
                Err(error) => return Err(format!("Hardware encoder event: {error}")),
            };
            let kind =
                unsafe { event.GetType() }.map_err(|e| format!("Read encoder event: {e}"))?;
            unsafe { event.GetStatus() }
                .map_err(|e| format!("Hardware encoding failed: {e}"))?
                .ok()
                .map_err(|e| format!("Hardware encoding failed: {e}"))?;
            if kind == METransformNeedInput.0 as u32 {
                self.need_input = (self.need_input + 1).min(4);
            } else if kind == METransformHaveOutput.0 as u32 {
                self.read_output()?;
            }
        }
        if self.need_input > 0 {
            if let Some(frame) = self.pending.take() {
                unsafe {
                    let buffer = MFCreateMemoryBuffer(frame.bytes.len() as u32)
                        .map_err(|e| format!("Allocate encoder input: {e}"))?;
                    let mut data = ptr::null_mut();
                    buffer
                        .Lock(&mut data, None, None)
                        .map_err(|e| format!("Lock encoder input: {e}"))?;
                    ptr::copy_nonoverlapping(frame.bytes.as_ptr(), data, frame.bytes.len());
                    buffer
                        .Unlock()
                        .map_err(|e| format!("Unlock encoder input: {e}"))?;
                    buffer
                        .SetCurrentLength(frame.bytes.len() as u32)
                        .map_err(|e| format!("Set encoder input length: {e}"))?;
                    let sample = MFCreateSample()
                        .map_err(|e| format!("Create encoder input sample: {e}"))?;
                    sample
                        .AddBuffer(&buffer)
                        .map_err(|e| format!("Attach encoder input: {e}"))?;
                    sample
                        .SetSampleTime(
                            frame
                                .timestamp_us
                                .checked_mul(10)
                                .ok_or("Video clock overflow")?,
                        )
                        .map_err(|e| format!("Set capture clock: {e}"))?;
                    sample
                        .SetSampleDuration(10_000_000 / self.fps as i64)
                        .map_err(|e| format!("Set frame duration: {e}"))?;
                    self.transform
                        .ProcessInput(0, &sample, 0)
                        .map_err(|e| format!("Submit hardware frame: {e}"))?;
                    self.need_input -= 1;
                }
            }
        }
        Ok(())
    }
    fn read_output(&mut self) -> Result<(), String> {
        let mut output = OutputBuffer::default();
        let mut status = 0;
        let info = unsafe { self.transform.GetOutputStreamInfo(0) }
            .map_err(|e| format!("Read encoder output size: {e}"))?;
        if info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 == 0 {
            if info.cbSize as usize > MAX_ACCESS_UNIT {
                return Err("Hardware encoder output exceeds limit".into());
            }
            unsafe {
                let sample = MFCreateSample().map_err(|e| format!("Create encoder output: {e}"))?;
                let buffer = MFCreateMemoryBuffer(info.cbSize.max(1))
                    .map_err(|e| format!("Allocate encoder output: {e}"))?;
                sample
                    .AddBuffer(&buffer)
                    .map_err(|e| format!("Attach encoder output: {e}"))?;
                output.0.pSample = ManuallyDrop::new(Some(sample));
            }
        }
        unsafe {
            self.transform
                .ProcessOutput(0, std::slice::from_mut(&mut output.0), &mut status)
        }
        .map_err(|e| format!("Receive encoded hardware frame: {e}"))?;
        if let Some(sample) = output.0.pSample.as_ref() {
            unsafe {
                let buffer = sample
                    .ConvertToContiguousBuffer()
                    .map_err(|e| format!("Read H.264 output: {e}"))?;
                let length = buffer
                    .GetCurrentLength()
                    .map_err(|e| format!("Read H.264 size: {e}"))?
                    as usize;
                if length == 0 || length > MAX_ACCESS_UNIT {
                    return Err("Hardware H.264 frame exceeds limit".into());
                }
                let mut data = ptr::null_mut();
                buffer
                    .Lock(&mut data, None, None)
                    .map_err(|e| format!("Lock H.264 frame: {e}"))?;
                let bytes = std::slice::from_raw_parts(data, length).to_vec();
                buffer
                    .Unlock()
                    .map_err(|e| format!("Unlock H.264 frame: {e}"))?;
                let bytes = annex_b(bytes)?;
                let key = sample.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0
                    || has_idr(&bytes);
                let timestamp_us = sample
                    .GetSampleTime()
                    .map_err(|e| format!("Read encoded capture clock: {e}"))?
                    / 10;
                if self.ready.len() >= 8 {
                    self.ready.pop_front();
                }
                self.ready.push_back(AccessUnit {
                    bytes,
                    timestamp_us,
                    key,
                });
            }
        }
        Ok(())
    }
}
impl Drop for MediaFoundationEncoder {
    fn drop(&mut self) {
        self.pending = None;
        self.ready.clear();
        unsafe {
            let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            let _ = self.activate.ShutdownObject();
        }
    }
}
unsafe fn media_type(
    subtype: windows::core::GUID,
    width: u32,
    height: u32,
    fps: u32,
) -> Result<IMFMediaType, String> {
    let media = MFCreateMediaType().map_err(|e| format!("Create video media type: {e}"))?;
    let result = (|| -> windows::core::Result<()> {
        media.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        media.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
        media.SetUINT32(&MF_MT_INTERLACE_MODE, 2)?;
        media.SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | height as u64)?;
        media.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)?;
        media.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1_u64 << 32) | 1)?;
        Ok(())
    })();
    result.map_err(|e| format!("Configure video media type: {e}"))?;
    Ok(media)
}
fn annex_b(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    if bytes.starts_with(&[0, 0, 1]) || bytes.starts_with(&[0, 0, 0, 1]) {
        return Ok(bytes);
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut offset = 0;
    while offset < bytes.len() {
        let header: [u8; 4] = bytes
            .get(offset..offset + 4)
            .ok_or("Invalid H.264 length header")?
            .try_into()
            .unwrap();
        offset += 4;
        let length = u32::from_be_bytes(header) as usize;
        if length == 0 || length > bytes.len() - offset {
            return Err("Invalid H.264 access unit".into());
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&bytes[offset..offset + length]);
        offset += length;
    }
    Ok(out)
}
fn has_idr(bytes: &[u8]) -> bool {
    bytes
        .windows(4)
        .any(|v| v[..3] == [0, 0, 1] && v[3] & 31 == 5)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_stalls_trigger_recovery_but_idle_and_delivered_frames_do_not() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut watch = OutputWatch::default();
        for ms in [0, 500, 1000, 1499] {
            watch.submitted(at(ms));
            assert!(watch.check(at(ms), false).is_ok());
        }
        watch.submitted(at(1500));
        assert!(watch.check(at(1500), false).is_err());
        assert!(watch.check(at(1500), true).is_ok());
        watch.submitted(at(1600));
        assert!(watch.check(at(9000), false).is_ok());
        watch.submitted(at(9100));
        assert!(watch.check(at(9100), false).is_ok());
    }
    #[test]
    fn gpu_preference_skips_virtual_and_unsupported_adapters_and_retries() {
        let mut tried = Vec::new();
        let devices = [
            (0x10de, true, 0),
            (0x8086, false, 1),
            (0x10de, false, 2),
            (0x1002, false, 3),
        ];
        let chosen = select_gpu(devices, |vendor, index| {
            tried.push((vendor, index));
            (index == 3).then_some(index)
        });
        assert_eq!(chosen, Some(3));
        assert_eq!(tried, [(Vendor::Nvidia, 2), (Vendor::Amd, 3)]);
        assert_eq!(
            select_gpu(devices, |vendor, _| Some(vendor)),
            Some(Vendor::Nvidia)
        );
        assert_eq!(select_gpu(devices, |_, _| None::<u8>), None);
    }
    #[test]
    fn timing_matches_timestamps_and_expires_after_a_pause() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut t = Timing::default();
        for n in 0..100 {
            t.submit(n, start);
        }
        assert_eq!(t.pending.len(), 64);
        t.complete(1, start);
        assert!(t.mean_ms(start).is_none());
        t.complete(99, start + Duration::from_millis(6));
        t.complete(98, start + Duration::from_millis(8));
        assert_eq!(t.mean_ms(start + Duration::from_millis(10)), Some(7.));
        assert_eq!(t.mean_ms(start + Duration::from_secs(3)), None);
    }
    #[test]
    fn access_units_are_bounded_and_normalized() {
        assert!(HardwareEncoder::new(0, 720, 30, 2_000_000).is_err());
        // These invalid cases return before COM startup or device enumeration.
        for (width, height, fps) in [
            (3842, 2160, 60),
            (3840, 2162, 60),
            (3839, 2160, 60),
            (3840, 2160, 120),
        ] {
            assert!(HardwareEncoder::new(width, height, fps, 32_000_000).is_err());
        }
        let bytes = annex_b(vec![0, 0, 0, 2, 0x65, 0x80, 0, 0, 0, 1, 0x41]).unwrap();
        assert!(has_idr(&bytes));
        assert!(annex_b(vec![0, 0, 0, 99, 1]).is_err());
    }
    #[test]
    #[ignore = "Explicit AMD GPU benchmark on generated RGBA, no desktop access"]
    fn amf_converts_and_scales_moving_screen_frames() {
        use std::time::{Duration, Instant};
        let (w, h) = (2560usize, 1440usize);
        let len = w * h * 4;
        let mut pixels = vec![0u8; len * 2];
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % w, i / w);
            p.copy_from_slice(&[
                (x / 15) as u8,
                (y / 9) as u8,
                (((x / 55) ^ (y / 55)) % 2 * 135) as u8,
                255,
            ]);
        }
        for (width, height, bps) in [(1920, 1080, 8_000_000), (2560, 1440, 16_000_000)] {
            let mut encoder = HardwareEncoder::new(width, height, 60, bps).unwrap();
            assert!(encoder.gpu_conversion());
            let mut latencies = Vec::new();
            let mut encoded = 0;
            let mut refreshed = false;
            let mut last = None;
            let mut sent = 0;
            let mut stream = Vec::new();
            for tick in 0..360 {
                if tick == 180 {
                    encoder.request_keyframe();
                }
                let offset = tick * (w * 5 + 9) * 4 % len;
                let start = Instant::now();
                let pts = tick as i64 * 1_000_000 / 60;
                encoder
                    .submit_amf(&pixels[offset..offset + len], w as u32, h as u32, true, pts)
                    .unwrap();
                sent += 1;
                let deadline = start + Duration::from_secs(2);
                loop {
                    let units = encoder.poll().unwrap();
                    if !units.is_empty() {
                        for unit in units {
                            assert!(last.is_none_or(|t| t < unit.timestamp_us));
                            assert_eq!(unit.timestamp_us, pts);
                            last = Some(unit.timestamp_us);
                            if tick == 0 {
                                assert!(unit.key);
                            }
                            if tick >= 180 && unit.key {
                                refreshed = true;
                            }
                            stream.extend_from_slice(&unit.bytes);
                            encoded += 1;
                        }
                        if tick >= 60 {
                            latencies.push(start.elapsed().as_secs_f64() * 1000.0);
                        }
                        break;
                    }
                    assert!(Instant::now() < deadline, "no AMF output at {tick}");
                    std::thread::sleep(Duration::from_micros(500));
                }
                std::thread::sleep(
                    Duration::from_secs_f64(1.0 / 60.0).saturating_sub(start.elapsed()),
                );
            }
            assert!(refreshed);
            assert_eq!(encoded, sent);
            latencies.sort_by(f64::total_cmp);
            println!("{width}x{height}: {encoded}/{sent} frames, {:.2} Mbps, median {:.2} ms p95 {:.2} ms",stream.len() as f64*8.0/6e6,latencies[150],latencies[284]);
        }
    }
    #[test]
    #[ignore = "Explicit synthetic GPU codec acceptance; no capture device"]
    fn actual_hardware_h264_encodes_generated_nv12() {
        let mut encoder = HardwareEncoder::new(1280, 720, 30, 2_000_000)
            .expect("Hardware H.264 needed for this opt-in acceptance");
        encoder.request_keyframe();
        encoder.set_bitrate(1_500_000);
        let start = std::time::Instant::now();
        let mut frames = 0;
        let mut bytes = 0;
        let mut key = false;
        for index in 0..30 {
            let mut nv12 = vec![128; 1280 * 720 * 3 / 2];
            nv12[..1280 * 720].fill(70 + index);
            encoder.submit_nv12(nv12, index as i64 * 33_333).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(33));
            for frame in encoder.poll().unwrap() {
                frames += 1;
                bytes += frame.bytes.len();
                key |= frame.key;
            }
        }
        for _ in 0..100 {
            for frame in encoder.poll().unwrap() {
                frames += 1;
                bytes += frame.bytes.len();
                key |= frame.key;
            }
            if frames >= 20 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(
            frames >= 20 && bytes > 0 && key,
            "Hardware encoder failed usable output"
        );
        println!("Hardware H.264 {}: {frames}/30 generated720pframes, {bytes}bytes, {:.3}s; CPU-staged NV12, no physical capture",encoder.name,start.elapsed().as_secs_f64());
    }
}
