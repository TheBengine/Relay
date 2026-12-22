//! Explicit local benchmark. No permission prompts, capture, network or saved frames.
use crate::hardware_encoder::HardwareEncoder;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub fn run() -> Result<Value, String> {
    let mut measurements = Vec::new();
    for (w, h, rate) in [(1920, 1080, 8_000_000), (2560, 1440, 16_000_000)] {
        measurements.push(match measure(w, h, rate) {
            Ok(value) => value,
            Err(error) => json!({"width":w,"height":h,"error":error}),
        });
    }
    if measurements.iter().all(|v| v.get("error").is_some()) {
        return Err(format!("No successful hardware run: {measurements:?}"));
    }
    Ok(
        json!({"input":"synthetic NV12","target_fps":60,"warmup_seconds":1,
        "duration_seconds":5,"measurements":measurements}),
    )
}

fn measure(w: u32, h: u32, rate: u32) -> Result<Value, String> {
    let mut encoder = HardwareEncoder::new(w, h, 60, rate)?;
    let pixels = (w * h) as usize;
    let mut source = vec![128u8; pixels * 2];
    for (i, p) in source.iter_mut().enumerate() {
        let (x, y) = (i % w as usize, i / w as usize);
        *p = (32 + ((x / 48 + y / 48) % 2) * 100 + (x / 16) % 90) as u8;
    }
    let mut latencies = Vec::new();
    let mut bytes = 0u64;
    let mut submitted = 0;
    let mut first_key = false;
    let mut second_key = false;
    let mut next = 0;
    let start = Instant::now();
    loop {
        let elapsed = start.elapsed();
        if elapsed >= Duration::from_millis(6500) {
            break;
        }
        let tick = (elapsed.as_micros() * 60 / 1_000_000) as usize;
        if tick >= next && tick < 360 {
            if next <= 180 && tick >= 180 {
                encoder.request_keyframe();
            }
            next = tick + 1;
            let offset = (tick * (w as usize * 3 + 7)) % pixels;
            let mut nv12 = vec![128u8; pixels * 3 / 2];
            nv12[..pixels].copy_from_slice(&source[offset..offset + pixels]);
            let pts = start.elapsed().as_micros() as i64;
            encoder.submit_nv12(nv12, pts)?;
            if pts >= 1_000_000 {
                submitted += 1;
            }
        }
        for frame in encoder.poll()? {
            first_key |= frame.key;
            second_key |= frame.key && frame.timestamp_us >= 3_000_000;
            if frame.timestamp_us < 1_000_000 {
                continue;
            }
            let age = start.elapsed().as_micros() as i64 - frame.timestamp_us;
            if age < 0 {
                return Err("Invalid output timestamp".into());
            }
            latencies.push(age);
            bytes += frame.bytes.len() as u64;
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    if !first_key || latencies.is_empty() {
        return Err(format!("No usable output from {}", encoder.name));
    }
    latencies.sort_unstable();
    let count = latencies.len();
    Ok(
        json!({"encoder":encoder.name,"width":w,"height":h,"submitted":submitted,
        "encoded":count,"fps":count as f64/5.,"mbps":bytes as f64*8./5e6,
        "median_ms":latencies[count/2] as f64/1000.,
        "p95_ms":latencies[(count*95).div_ceil(100)-1] as f64/1000.,
        "keyframe_after_request":second_key}),
    )
}
