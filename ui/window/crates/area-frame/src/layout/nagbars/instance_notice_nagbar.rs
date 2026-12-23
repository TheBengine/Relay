// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/nagbars/InstanceNoticeNagbar.tsx

use super::instance_notice_state::{instance_notice_dismissals, use_visible_instance_notice};
use super::nagbar::Nagbar;
use super::nagbar_button::NagbarButton;
use super::nagbar_content::NagbarContent;
use super::nagbar_tones;
use crate::awaiting::user_area::open_in_app_or_external_url;
use base::tr;
use view::prelude::*;

#[component]
pub fn InstanceNoticeNagbar() -> Node {
    let Some(notice) = use_visible_instance_notice() else { return Node::Empty };
    let tone = nagbar_tones::MAINTENANCE;
    let id = notice.id;
    let url = notice.url.filter(|url| !url.is_empty());
    jsx! {
        <Nagbar backgroundColor={tone.background_color} textColor={tone.text_color} dismissible={true}
            onDismiss={move || instance_notice_dismissals().dismiss(&id)}>
            <NagbarContent message={notice.message}
                actions={url.map(|url| jsx! {
                    <NagbarButton onClick={move || open_in_app_or_external_url(&url)}>{tr!("Learn more")}</NagbarButton>
                })} />
        </Nagbar>
    }
}
