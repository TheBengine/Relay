// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/ConnectionNagbar.tsx

// Without the rows remembered from the last start, the status page and the account switcher (Relay has its own).

use super::nagbar::Nagbar;
use super::nagbar_button::NagbarButton;
use super::nagbar_content::NagbarContent;
use super::nagbar_tones;
use crate::awaiting::user_area::{retry_stalled_connection, Typing};
use crate::hooks::use_connection_notice::use_connection_notice;
use base::{texts, tr};
use css::ConnectionNagbar as styles;
use view::prelude::*;

const TYPING_INDICATOR_VIEWBOX_SCALE: f64 = 20.0;

#[component]
pub fn ConnectionNagbar() -> Node {
    let Some(notice) = use_connection_notice() else { return Node::Empty };
    let tone = nagbar_tones::NEUTRAL;
    jsx! {
        <Nagbar backgroundColor={tone.background_color} textColor={tone.text_color.clone()}>
            <NagbarContent
                message={jsx! {
                    <div className={styles::message} data-flx="app.app-layout.nagbars.connection-nagbar.message">
                        <Typing className={styles::indicator} size={TYPING_INDICATOR_VIEWBOX_SCALE} color={tone.text_color} />
                        <span data-flx="app.app-layout.nagbars.connection-nagbar.span">{notice.message}</span>
                    </div>
                }}
                actions={notice.show_retry.then(|| jsx! {
                    <NagbarButton onClick={retry_stalled_connection}>{tr!(texts::TRY_AGAIN)}</NagbarButton>
                })} />
        </Nagbar>
    }
}
