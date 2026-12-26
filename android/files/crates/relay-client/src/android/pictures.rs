//! Call video into the page: Android's side of `video_frames.rs`. One message
//! has the pixels first, so that the page can use them where they lie, then
//! what they are, then the length of that.
use std::borrow::Cow;

/// The largest picture that is handed over whole. No phone shows more, and
/// each one is copied several times.
const LARGEST: usize = 1920 * 1088;

/// A quarter of the pixels, each the middle of four.
fn halved(pixels: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() / 4);
    for y in 0..height / 2 {
        let (upper, lower) = pixels[2 * y * width * 4..].split_at(width * 4);
        for x in 0..width / 2 {
            for part in 0..4 {
                let at = x * 8 + part;
                let sum = u16::from(upper[at]) + u16::from(upper[at + 4]) + u16::from(lower[at]) + u16::from(lower[at + 4]);
                out.push((sum / 4) as u8);
            }
        }
    }
    out
}

pub(super) fn write(
    _: &(),
    stream: &str,
    slot: u32,
    _: Option<usize>,
    pixels: &[u8],
    event: &str,
) -> Result<(), String> {
    let mut event: serde_json::Value = serde_json::from_str(event).map_err(|error| error.to_string())?;
    let side = |name: &str| event["value"][name].as_u64().unwrap_or(0) as usize;
    let (width, height) = (side("width"), side("height"));
    if width < 2 || height < 2 || pixels.len() != width * height * 4 {
        return Err(format!("a picture of {} bytes is not {width}×{height}", pixels.len()));
    }
    let mut pixels = Cow::Borrowed(pixels);
    if width * height > LARGEST {
        pixels = halved(&pixels, width, height).into();
        event["value"]["width"] = (width / 2).into();
        event["value"]["height"] = (height / 2).into();
    }
    let what = serde_json::json!({"stream": stream, "slot": slot, "event": event}).to_string();
    let length = (what.len() as u32).to_le_bytes();
    crate::android::picture(&[&pixels, what.as_bytes(), &length])
        .then_some(())
        .ok_or_else(|| "there is no window".into())
}

/// The page forgets a stream's pictures with the stream.
pub(super) fn close(_: &str) {}
