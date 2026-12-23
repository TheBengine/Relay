// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/StreamerModeNagbar.tsx

use super::nagbar::Nagbar;
use super::nagbar_button::NagbarButton;
use super::nagbar_content::NagbarContent;
use super::nagbar_tones;
use crate::awaiting::user_area::{disable_streamer_mode, dismiss_streamer_mode_bar};
use base::tr;
use view::prelude::*;

#[component]
pub fn StreamerModeNagbar() -> Node {
    let tone = nagbar_tones::STREAMER;
    jsx! {
        <Nagbar backgroundColor={tone.background_color} textColor={tone.text_color} dismissible={true}
            onDismiss={dismiss_streamer_mode_bar}>
            <NagbarContent message={tr!("Streaming privacy is on. Names are shortened.")}
                actions={jsx! { <NagbarButton onClick={disable_streamer_mode}>{tr!("Turn off")}</NagbarButton> }} />
        </Nagbar>
    }
}
