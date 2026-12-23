// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/info_alert/InfoAlert.tsx

use css::InfoAlert as styles;
use icons::InfoIcon;
use crate::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn InfoAlert(children: Node, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    jsx! {
        <div className={cx![styles::alert, class_name]} role="note" data-flx="ui.info-alert.info-alert.alert" {..rest}>
            <InfoIcon size={rem_from_px(20.0)} weight="fill" className={styles::icon} aria-hidden={true} data-flx="ui.info-alert.info-alert.icon" />
            <p className={styles::text} data-flx="ui.info-alert.info-alert.text">{children}</p>
        </div>
    }
}
