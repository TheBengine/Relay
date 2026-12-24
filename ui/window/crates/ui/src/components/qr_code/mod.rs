// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/QRCodeCanvas.tsx

mod encode;
#[cfg(test)]
mod tests;

use encode::QrCode;
use host::log::Logger;
use ui_base::theme::rem_from_px;
use view::prelude::*;
use view::web::{CanvasRenderingContext2d, HtmlCanvasElement};

const LOGGER: Logger = Logger::new("QRCodeCanvas");
const PADDING: u32 = 10;

fn context_of(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

/// The code alone, black on nothing. A dot of the picture belongs to the square that its corner lies in.
fn draw_code(code: &QrCode, size: u32) -> Option<HtmlCanvasElement> {
    let squares = code.size as f64;
    let (scale, side) = if f64::from(size) >= squares { (f64::from(size) / squares, size) } else { (4.0, code.size as u32 * 4) };
    let canvas: HtmlCanvasElement = dom::document().create_element("canvas").ok()?.unchecked_into();
    canvas.set_width(side);
    canvas.set_height(side);
    let context = context_of(&canvas)?;
    context.set_fill_style_str("#000000");
    let square = |dot: u32| (f64::from(dot) / scale) as usize;
    for row in 0..side {
        let mut start = 0;
        while start < side {
            let end = (start..side).find(|dot| !code.is_dark(square(row), square(*dot))).unwrap_or(side);
            context.fill_rect(start.into(), row.into(), (end - start).into(), 1.0);
            start = end + 1;
        }
    }
    Some(canvas)
}

fn draw(canvas: &HtmlCanvasElement, data: &str, size: u32) -> Option<()> {
    let total = size + PADDING * 2;
    canvas.set_width(total);
    canvas.set_height(total);
    let context = context_of(canvas)?;
    context.set_fill_style_str("white");
    context.fill_rect(0.0, 0.0, total.into(), total.into());
    let Some(code) = QrCode::new(data) else {
        LOGGER.error("No code for this text");
        return None;
    };
    context.draw_image_with_html_canvas_element(&draw_code(&code, size)?, PADDING.into(), PADDING.into()).ok()
}

/// `data` as a code for a telephone's camera. The rounding of the corners is the element's own.
#[component]
pub fn QRCodeCanvas(data: Str, #[default(100)] size: u32) -> Node {
    let canvas = use_ref(|| None::<HtmlCanvasElement>);
    use_effect((data.clone(), size), move || {
        if let Some(canvas) = canvas.get() {
            draw(&canvas, &data, size);
        }
    });
    jsx! {
        <canvas ref={canvas} style={style! { "border-radius" => rem_from_px(10.0), "background-color" => "white" }}
            data-flx="ui.qr-code-canvas.canvas" />
    }
}
