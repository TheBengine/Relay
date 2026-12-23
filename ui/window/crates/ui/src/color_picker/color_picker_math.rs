// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/floating/ColorPickerMath.ts

use super::color::Hsb;
use view::web::DomRect;

fn clamp_unit(value: f64) -> f64 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

pub fn get_unit_point_from_client_position(client_x: f64, client_y: f64, rect: &DomRect) -> Option<(f64, f64)> {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    Some((clamp_unit((client_x - rect.left()) / rect.width()), clamp_unit((client_y - rect.top()) / rect.height())))
}

pub fn get_unit_value_from_client_x(client_x: f64, rect: &DomRect) -> Option<f64> {
    (rect.width() > 0.0).then(|| clamp_unit((client_x - rect.left()) / rect.width()))
}

pub fn get_color_with_saturation_brightness(color: Hsb, (x, y): (f64, f64)) -> Hsb {
    Hsb { saturation: x * 100.0, brightness: (1.0 - y) * 100.0, ..color }
}

pub fn get_color_with_hue(color: Hsb, unit_value: f64) -> Hsb {
    Hsb { hue: clamp_unit(unit_value) * 360.0, ..color }
}

pub fn get_color_with_alpha(color: Hsb, unit_value: f64) -> Hsb {
    Hsb { alpha: clamp_unit(unit_value), ..color }
}

pub fn should_sync_picker_color_from_prop(prop_color: Hsb, picker_color: Hsb) -> bool {
    prop_color.hexa() != picker_color.hexa()
}
