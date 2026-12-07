//! The unread count as a small badge on Relay's taskbar button.
//!
//! Windows draws an overlay icon over the lower right of a taskbar button
//! (`ITaskbarList3::SetOverlayIcon`). Relay paints the badge itself: a red
//! disc with the count, `9+` above nine. The badge also has a text
//! description for screen readers.
#![cfg_attr(not(windows), allow(dead_code))]

/// What the badge shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    None,
    Count(u8),
    Many,
}

impl Badge {
    pub fn for_count(count: u64) -> Self {
        match count {
            0 => Badge::None,
            1..=9 => Badge::Count(count as u8),
            _ => Badge::Many,
        }
    }

    fn glyphs(self) -> &'static [usize] {
        const DIGITS: [[usize; 1]; 10] = [[0], [1], [2], [3], [4], [5], [6], [7], [8], [9]];
        match self {
            Badge::None => &[],
            Badge::Count(n) => &DIGITS[n.min(9) as usize],
            Badge::Many => &[9, 10],
        }
    }
}

/// 3×5 pixel glyphs: digits 0–9, then `+`. One row per u8, high bits left.
const FONT: [[u8; 5]; 11] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
    [0b000, 0b010, 0b111, 0b010, 0b000],
];

/// Premultiplied BGRA pixels, top row first, for a `size`×`size` icon.
pub fn pixels(size: usize, badge: Badge) -> Vec<[u8; 4]> {
    let mut out = vec![[0u8; 4]; size * size];
    let radius = size as f32 / 2.0;
    // Red disc with a soft edge.
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - radius;
            let dy = y as f32 + 0.5 - radius;
            let coverage = (radius - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let a = (coverage * 255.0).round() as u8;
            let scale = |c: u8| ((c as u16 * a as u16) / 255) as u8;
            // #E5383B in BGRA, premultiplied.
            out[y * size + x] = [scale(0x3B), scale(0x38), scale(0xE5), a];
        }
    }
    let glyphs = badge.glyphs();
    if glyphs.is_empty() {
        return out;
    }
    // The largest whole scale whose text fits in about 60% of the disc.
    let columns = glyphs.len() * 4 - 1;
    let mut scale = 1;
    while (scale + 1) * 5 <= size * 6 / 10 && (scale + 1) * columns <= size * 7 / 10 {
        scale += 1;
    }
    let width = columns * scale;
    let height = 5 * scale;
    let left = (size.saturating_sub(width) + 1) / 2;
    let top = (size.saturating_sub(height) + 1) / 2;
    for (index, &glyph) in glyphs.iter().enumerate() {
        for (row, bits) in FONT[glyph].iter().enumerate() {
            for column in 0..3 {
                if bits & (0b100 >> column) == 0 {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        let x = left + (index * 4 + column) * scale + sx;
                        let y = top + row * scale + sy;
                        if x < size && y < size {
                            out[y * size + x] = [255, 255, 255, 255];
                        }
                    }
                }
            }
        }
    }
    out
}

#[cfg(windows)]
mod platform {
    use super::{pixels, Badge};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::time::{Duration, Instant};
    use windows::{
        core::HSTRING,
        Win32::{
            Foundation::{HANDLE, HWND},
            Graphics::Gdi::{
                CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER,
                BI_RGB, DIB_RGB_COLORS, HDC,
            },
            System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            UI::{
                Shell::{ITaskbarList3, TaskbarList},
                WindowsAndMessaging::{
                    CreateIconIndirect, DestroyIcon, GetSystemMetrics, HICON, ICONINFO,
                    SM_CXSMICON,
                },
            },
        },
    };

    const RETRY_AFTER: Duration = Duration::from_secs(2);

    pub struct Taskbar {
        window: HWND,
        list: Option<ITaskbarList3>,
        shown: Option<Badge>,
        icon: Option<HICON>,
        failed_at: Option<Instant>,
    }

    impl Taskbar {
        pub fn bind(cc: &eframe::CreationContext<'_>) -> Option<Self> {
            let RawWindowHandle::Win32(handle) = cc.window_handle().ok()?.as_raw() else {
                return None;
            };
            Some(Self {
                window: HWND(handle.hwnd.get() as *mut _),
                list: None,
                shown: None,
                icon: None,
                failed_at: None,
            })
        }

        /// Shows `badge` with `description` for screen readers. Cheap when unchanged.
        pub fn show(&mut self, badge: Badge, description: &str) {
            if self.shown == Some(badge) {
                return;
            }
            // The taskbar button may not exist yet just after start.
            if self
                .failed_at
                .is_some_and(|at| at.elapsed() < RETRY_AFTER)
            {
                return;
            }
            if self.list.is_none() {
                self.list = unsafe {
                    CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                }
                .ok()
                .filter(|list| unsafe { list.HrInit() }.is_ok());
            }
            let Some(list) = &self.list else {
                self.failed_at = Some(Instant::now());
                return;
            };
            let icon = if badge == Badge::None {
                None
            } else {
                match make_icon(badge) {
                    Some(icon) => Some(icon),
                    None => {
                        self.failed_at = Some(Instant::now());
                        return;
                    }
                }
            };
            let text = HSTRING::from(description);
            let result = unsafe {
                list.SetOverlayIcon(self.window, icon.unwrap_or_default(), &text)
            };
            if result.is_ok() {
                if let Some(old) = std::mem::replace(&mut self.icon, icon) {
                    unsafe {
                        let _ = DestroyIcon(old);
                    }
                }
                self.shown = Some(badge);
                self.failed_at = None;
            } else {
                if let Some(icon) = icon {
                    unsafe {
                        let _ = DestroyIcon(icon);
                    }
                }
                self.failed_at = Some(Instant::now());
            }
        }
    }

    impl Drop for Taskbar {
        fn drop(&mut self) {
            if let Some(list) = &self.list {
                unsafe {
                    let _ = list.SetOverlayIcon(self.window, HICON::default(), &HSTRING::new());
                }
            }
            if let Some(icon) = self.icon.take() {
                unsafe {
                    let _ = DestroyIcon(icon);
                }
            }
        }
    }

    fn make_icon(badge: Badge) -> Option<HICON> {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64) as usize;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        unsafe {
            let color = CreateDIBSection(
                HDC::default(),
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE::default(),
                0,
            )
            .ok()?;
            if bits.is_null() {
                let _ = DeleteObject(color);
                return None;
            }
            let source = pixels(size, badge);
            std::ptr::copy_nonoverlapping(
                source.as_ptr() as *const u8,
                bits as *mut u8,
                size * size * 4,
            );
            // An all-zero mask: the colour bitmap's alpha decides transparency.
            let mask_bits = vec![0u8; size.div_ceil(16) * 2 * size];
            let mask = CreateBitmap(size as i32, size as i32, 1, 1, Some(mask_bits.as_ptr() as *const _));
            let icon = CreateIconIndirect(&ICONINFO {
                fIcon: true.into(),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask,
                hbmColor: color,
            });
            let _ = DeleteObject(color);
            let _ = DeleteObject(mask);
            icon.ok()
        }
    }
}

#[cfg(windows)]
pub use platform::Taskbar;

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(size: usize, badge: Badge) -> usize {
        pixels(size, badge).iter().filter(|p| *p == &[255, 255, 255, 255]).count()
    }

    #[test]
    fn counts_become_badges() {
        assert_eq!(Badge::for_count(0), Badge::None);
        assert_eq!(Badge::for_count(7), Badge::Count(7));
        assert_eq!(Badge::for_count(10), Badge::Many);
        assert_eq!(Badge::for_count(u64::MAX), Badge::Many);
    }

    #[test]
    fn the_disc_is_round_and_the_text_white_and_inside() {
        for size in [16, 20, 24, 32] {
            let plain = pixels(size, Badge::None);
            assert_eq!(plain[0][3], 0, "corners stay transparent");
            assert_eq!(plain[(size / 2) * size + size / 2][3], 255);
            assert_eq!(lit(size, Badge::None), 0);
            // "1" uses 7 of the 15 glyph cells, "8" uses 13.
            assert!(lit(size, Badge::Count(8)) > lit(size, Badge::Count(1)));
            assert!(lit(size, Badge::Many) > lit(size, Badge::Count(9)));
            for (index, pixel) in pixels(size, Badge::Many).iter().enumerate() {
                if pixel == &[255, 255, 255, 255] {
                    let (x, y) = (index % size, index / size);
                    let (dx, dy) = (x as f32 + 0.5 - size as f32 / 2.0, y as f32 + 0.5 - size as f32 / 2.0);
                    assert!((dx * dx + dy * dy).sqrt() < size as f32 / 2.0, "{size}: text outside the disc");
                }
            }
        }
    }
}
