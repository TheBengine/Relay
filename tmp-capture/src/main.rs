use std::time::{Duration, Instant};
use windows::{core::*, Foundation::TimeSpan, Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}},
 Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::IDXGIDevice, Dwm::*}, System::WinRT::{*, Direct3D11::*, Graphics::Capture::*}, UI::WindowsAndMessaging::*}};
fn main() -> Result<()> { unsafe {
    RoInitialize(RO_INIT_MULTITHREADED)?;
    let hwnd = FindWindowW(w!("RelayTestWindow"), None)?;
    let mut t = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    println!("timing {:?}", DwmGetCompositionTimingInfo(HWND::default(), &mut t));
    let (rr, rc) = (t.rateRefresh, t.rateCompose);
    println!("refresh {}/{} compose {}/{}", {rr.uiNumerator}, {rr.uiDenominator}, {rc.uiNumerator}, {rc.uiDenominator});
    let s = Instant::now(); let mut n = 0; while s.elapsed() < Duration::from_secs(3) { let _ = DwmFlush(); n += 1; } println!("DwmFlush {}/s", n / 3);
    let mut dev = None;
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, None)?;
    let d: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.unwrap().cast::<IDXGIDevice>()?)?.cast()?;
    let interop: IGraphicsCaptureItemInterop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
    for round in 0..2 { for (name, min) in [("default", None), ("1 ms", Some(10_000)), ("10 ms", Some(100_000))] { for hold in [false, true] {
        let item: GraphicsCaptureItem = interop.CreateForWindow(hwnd)?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, item.Size()?)?;
        let session = pool.CreateCaptureSession(&item)?;
        let was = session.MinUpdateInterval().map(|v| v.Duration);
        let set = min.map(|v| session.SetMinUpdateInterval(TimeSpan { Duration: v }).is_ok());
        session.StartCapture()?;
        std::thread::sleep(Duration::from_millis(500));
        let (s, mut n, mut last, mut kept, mut gaps) = (Instant::now(), 0, 0i64, None::<Direct3D11CaptureFrame>, std::collections::BTreeMap::new());
        while s.elapsed() < Duration::from_secs(4) {
            if let Ok(f) = pool.TryGetNextFrame() {
                let at = f.SystemRelativeTime()?.Duration;
                if last > 0 { *gaps.entry((at - last + 5000) / 10_000).or_insert(0) += 1; }
                last = at; n += 1;
                if let Some(k) = kept.take() { k.Close()?; }
                if hold { kept = Some(f) } else { f.Close()?; }
            } else { std::thread::sleep(Duration::from_millis(1)); }
        }
        println!("round {round} {name} hold {hold}: was {was:?} set {set:?} {:.1}/s gaps ms {gaps:?}", n as f64 / 4.0);
        drop(kept); session.Close()?; pool.Close()?;
    }}}
    Ok(())
}}
