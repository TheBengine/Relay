// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/form/ComboboxNumericInput.ts

use super::ComboboxOption;
use ui_base::utils::js;
use view::Str;

const DIGIT_GROUP_SEPARATOR: &str = "(?<=\\d)[,.'\\u2019\\s\\u00a0\\u202f](?=\\d{3}(?!\\d))";

pub fn parse_numeric_input(input_value: &str) -> Option<f64> {
    let joined = js::replace(js::trim(input_value), DIGIT_GROUP_SEPARATOR, |_| String::new());
    let found = js::matches(&joined, "[0-9]+(?:[.,][0-9]+)?");
    found.first()?.group(0).replace(',', ".").parse().ok().filter(|number: &f64| number.is_finite())
}

/// The value of the option nearest to the number typed; the options' values are numbers.
pub fn resolve_nearest_numeric_option(input_value: &str, options: &[ComboboxOption]) -> Option<Str> {
    let typed = parse_numeric_input(input_value)?;
    let mut nearest: Option<(f64, &Str)> = None;
    for value in options.iter().filter_map(|option| option.value.as_ref()) {
        let Ok(number) = value.parse::<f64>() else { continue };
        let distance = (number - typed).abs();
        if nearest.is_none_or(|(least, _)| distance < least) {
            nearest = Some((distance, value));
        }
    }
    nearest.map(|(_, value)| value.clone())
}
