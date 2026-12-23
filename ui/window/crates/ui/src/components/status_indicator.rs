// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/StatusIndicator.tsx

use crate::theme::rem_from_px;
use crate::utils::status_types::status_type_label;
use base::constants::status_constants::status_types::{INVISIBLE, OFFLINE};
use css::StatusIndicator as styles;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StatusAppearance {
    #[default]
    Default,
    Monochrome,
}

#[component]
pub fn StatusIndicator(
    status: Str,
    #[default(12.0)] size: f64,
    class_name: Option<Str>,
    #[default(StatusAppearance::Default)] appearance: StatusAppearance,
    monochrome_color: Option<Str>,
) -> Node {
    let status = if status == INVISIBLE { Str::Static(OFFLINE) } else { status };
    let label = status_type_label(&status);
    let fill = match appearance {
        StatusAppearance::Monochrome => monochrome_color.unwrap_or("currentColor".into()),
        StatusAppearance::Default => format!("var(--status-{status})").into(),
    };
    jsx! {
        <svg
            className={cx![class_name, styles::displayBlock]}
            width={rem_from_px(size)}
            height={rem_from_px(size)}
            viewBox="0 0 1 1"
            preserveAspectRatio="none"
            aria-hidden={false}
            aria-label={base::tr!("{label} status", label)}
            role="img"
            data-flx="ui.status-indicator.display-block"
        >
            <rect x={0} y={0} width={1} height={1} fill={fill} mask={format!("url(#flx-mask-presence-{status})")}
                data-flx="ui.status-indicator.rect" />
        </svg>
    }
}
