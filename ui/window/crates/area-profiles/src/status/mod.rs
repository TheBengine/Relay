// SPDX-License-Identifier: AGPL-3.0-or-later

//! The own status: the text under a name, its window, and what opens on the own name at the bottom left.

pub mod custom_status_display;
mod custom_status_modal;
mod user_area_popout;

use custom_status_display::CustomStatusDisplay;
use state::slots::{self, CustomStatusShown};
use user_area_popout::UserAreaPopout;
use view::prelude::*;

pub fn register() {
    slots::USER_AREA_POPOUT.fill(|()| jsx! { <UserAreaPopout /> });
    slots::CUSTOM_STATUS.fill(|shown: CustomStatusShown| jsx! {
        <CustomStatusDisplay userId={shown.user} className={shown.class_name.map(Str::from)} showTooltip={shown.show_tooltip}
            constrained={shown.constrained} animateOnParentHover={shown.animate_on_parent_hover} />
    });
}
