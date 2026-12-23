// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/CustomCssOffNagbar.tsx

use super::nagbar::Nagbar;
use super::nagbar_button::NagbarButton;
use super::nagbar_content::NagbarContent;
use super::nagbar_tones;
use crate::awaiting::user_area::set_custom_css_off;
use base::tr;
use view::prelude::*;

#[component]
pub fn CustomCssOffNagbar() -> Node {
    let tone = nagbar_tones::NEUTRAL;
    jsx! {
        <Nagbar backgroundColor={tone.background_color} textColor={tone.text_color}>
            <NagbarContent message={tr!("Custom CSS is off.")}
                actions={jsx! { <NagbarButton onClick={|| set_custom_css_off(false)}>{tr!("Turn on")}</NagbarButton> }} />
        </Nagbar>
    }
}
