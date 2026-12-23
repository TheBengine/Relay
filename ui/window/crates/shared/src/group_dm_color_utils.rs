// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/GroupDMColorUtils.ts

const GROUP_DM_COLORS: [&str; 8] =
    ["#2563EB", "#7C3AED", "#C026D3", "#E11D48", "#EA580C", "#059669", "#0D9488", "#0E7490"];

fn hash_string(value: &str) -> i32 {
    value.encode_utf16().fold(0i32, |hash, unit| {
        (hash << 5).wrapping_sub(hash).wrapping_add(i32::from(unit))
    })
}

pub fn get_group_dm_accent_color(channel_id: &str) -> &'static str {
    let at = hash_string(channel_id).unsigned_abs() as usize % GROUP_DM_COLORS.len();
    GROUP_DM_COLORS.get(at).copied().unwrap_or("#2563EB")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_those_of_the_source() {
        // Worked out with the TypeScript function in node.
        for (id, color) in EXPECTED {
            assert_eq!(get_group_dm_accent_color(id), color, "{id}");
        }
    }

    const EXPECTED: [(&str, &str); 5] = [("", "#2563EB"), ("1", "#7C3AED"), ("1410000000000000123", "#2563EB"), ("1399999999999999999", "#7C3AED"), ("987654321098765432", "#0E7490")];
}
