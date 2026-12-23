// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/components/Spinner.tsx

use crate::i18n::Trans;
use base::tr;
use css::Spinner as styles;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SpinnerSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[component]
pub fn Spinner(class_name: Option<Str>, #[default(SpinnerSize::Medium)] size: SpinnerSize) -> Node {
    let size = match size {
        SpinnerSize::Small => styles::small,
        SpinnerSize::Medium => styles::medium,
        SpinnerSize::Large => styles::large,
    };
    jsx! {
        <span className={cx![styles::spinner, class_name]} data-flx="ui.spinner.spinner">
            <span className={styles::spinnerInner} data-flx="ui.spinner.spinner-inner">
                <span className={cx![styles::spinnerItem, size]} data-flx="ui.spinner.spinner-item" />
                <span className={cx![styles::spinnerItem, size, styles::delay1]} data-flx="ui.spinner.spinner-item--2" />
                <span className={cx![styles::spinnerItem, size, styles::delay2]} data-flx="ui.spinner.spinner-item--3" />
            </span>
            <span className={styles::srOnly} data-flx="ui.spinner.sr-only"><Trans>{tr!("Loading…")}</Trans></span>
        </span>
    }
}
