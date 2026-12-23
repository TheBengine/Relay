// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/WindowsFontNagbar.tsx

use super::nagbar::Nagbar;
use super::nagbar_button::NagbarButton;
use super::nagbar_content::NagbarContent;
use super::nagbar_tones;
use crate::awaiting::user_area::{dismiss_windows_font_bar, open_windows_font_setting};
use base::tr;
use view::prelude::*;

#[component]
pub fn WindowsFontNagbar() -> Node {
    let tone = nagbar_tones::BRAND;
    jsx! {
        <Nagbar backgroundColor={tone.background_color} textColor={tone.text_color} dismissible={true}
            onDismiss={dismiss_windows_font_bar}>
            <NagbarContent
                message={tr!("Text on Windows now uses the system font. You can switch back to Fluxer Sans in settings.")}
                actions={jsx! { <NagbarButton onClick={open_windows_font_setting}>{tr!("Switch back to Fluxer Sans")}</NagbarButton> }} />
        </Nagbar>
    }
}
