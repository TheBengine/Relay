//! The phone's cameras. The app opens one (`Camera.kt`) and hands its pictures
//! over in the camera's own form; here they become upright RGBA pictures.
use crate::capture::{CaptureSource, SourceKind};
use image::{DynamicImage, RgbaImage};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Newest {
    open: bool,
    picture: Option<RgbaImage>,
    problem: Option<String>,
}

static NEWEST: Mutex<Newest> = Mutex::new(Newest { open: false, picture: None, problem: None });
static CAME: Condvar = Condvar::new();

fn newest() -> std::sync::MutexGuard<'static, Newest> {
    NEWEST.lock().unwrap_or_else(|held| held.into_inner())
}

/// The front camera is first: it is the one a call starts with.
pub(crate) fn list() -> Vec<CaptureSource> {
    let answer = phone::ask("camera.list", Value::Null).unwrap_or_default();
    let text = |camera: &Value, key: &str| camera[key].as_str().map(str::to_owned);
    let cameras = answer.as_array().into_iter().flatten();
    cameras
        .filter_map(|camera| {
            Some(CaptureSource {
                id: format!("camera:{}", text(camera, "id")?),
                name: text(camera, "name")?,
                kind: SourceKind::Camera,
                width: 0,
                height: 0,
            })
        })
        .collect()
}

/// Closes the camera when the capture ends, however it ends.
struct Opened;
impl Drop for Opened {
    fn drop(&mut self) {
        *newest() = Newest::default();
        super::tell("camera.close", Value::Null);
    }
}

/// Opens a camera; waits while the person is asked for permission. The result
/// gives one picture at each call.
pub(crate) fn open(
    id: &str,
    size: (u32, u32),
    fps: u32,
    stop: Arc<AtomicBool>,
) -> Result<(impl FnMut() -> Result<DynamicImage, String>, String), String> {
    *newest() = Newest { open: true, ..Newest::default() };
    let opened = Opened;
    let answer = phone::ask("camera.open", json!({
        "id": id.trim_start_matches("camera:"),
        "width": size.0,
        "height": size.1,
        "fps": fps,
    }))
    .unwrap_or_default();
    if let Some(problem) = answer["problem"].as_str() {
        return Err(problem.into());
    }
    let format = answer["format"].as_str().ok_or("The camera did not open. Try again.")?.to_owned();
    let next = move || {
        let _open = &opened;
        let since = Instant::now();
        let mut newest = newest();
        loop {
            if let Some(problem) = newest.problem.take() {
                return Err(problem);
            }
            if let Some(picture) = newest.picture.take() {
                return Ok(DynamicImage::ImageRgba8(picture));
            }
            if stop.load(Ordering::Acquire) {
                return Err("Camera request cancelled".into());
            }
            if since.elapsed() > Duration::from_secs(8) {
                return Err("The camera stopped giving pictures. Turn it on again.".into());
            }
            newest = CAME
                .wait_timeout(newest, Duration::from_millis(100))
                .unwrap_or_else(|held| held.into_inner())
                .0;
        }
    };
    Ok((next, format))
}

pub(super) fn failed(problem: &str) {
    let mut newest = newest();
    if newest.open {
        newest.problem = Some(problem.into());
        CAME.notify_all();
    }
}

/// One plane of a picture: its bytes, the length of a row and the distance
/// from one value to the next.
pub(super) struct Plane<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) row: usize,
    pub(super) step: usize,
}

/// A picture of the camera, on the camera's thread. Left out while the last
/// one waits, so that a slow connection costs no work here.
pub(super) fn arrived(planes: [Plane; 3], width: usize, height: usize, turned: u32) {
    {
        let newest = newest();
        if !newest.open || newest.picture.is_some() {
            return;
        }
    }
    let Some(picture) = upright(&planes, width, height, turned) else {
        return;
    };
    let mut newest = newest();
    if newest.open {
        newest.picture = Some(picture);
        CAME.notify_all();
    }
}

/// Turns the picture clockwise by `turned` degrees and makes it RGBA.
fn upright(planes: &[Plane; 3], width: usize, height: usize, turned: u32) -> Option<RgbaImage> {
    let [luma, blue, red] = planes;
    let fits = |plane: &Plane, w: usize, h: usize| {
        plane.step > 0 && w > 0 && h > 0 && (h - 1) * plane.row + (w - 1) * plane.step < plane.bytes.len()
    };
    if !fits(luma, width, height) || !fits(blue, width.div_ceil(2), height.div_ceil(2)) || !fits(red, width.div_ceil(2), height.div_ceil(2)) {
        return None;
    }
    let sideways = turned == 90 || turned == 270;
    let (w, h) = if sideways { (height, width) } else { (width, height) };
    let mut out = vec![255u8; w * h * 4];
    for y in 0..height {
        // Where the row starts in the upright picture and which way it runs.
        let (start, along) = match turned {
            90 => (height - 1 - y, w as isize),
            180 => ((height - 1 - y) * w + width - 1, -1),
            270 => ((width - 1) * w + y, -(w as isize)),
            _ => (y * w, 1),
        };
        let mut at = start as isize;
        let (row, half) = (&luma.bytes[y * luma.row..], y / 2);
        for x in 0..width {
            let light = i32::from(row[x * luma.step]);
            let b = i32::from(blue.bytes[half * blue.row + x / 2 * blue.step]) - 128;
            let r = i32::from(red.bytes[half * red.row + x / 2 * red.step]) - 128;
            let to = at as usize * 4;
            // BT.601 over the full range, as Android's cameras give it.
            out[to] = (light + ((91_881 * r) >> 16)).clamp(0, 255) as u8;
            out[to + 1] = (light - ((22_554 * b + 46_802 * r) >> 16)).clamp(0, 255) as u8;
            out[to + 2] = (light + ((116_130 * b) >> 16)).clamp(0, 255) as u8;
            at += along;
        }
    }
    RgbaImage::from_raw(w as u32, h as u32, out)
}
