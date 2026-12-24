// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/NagbarButton.tsx

use css::NagbarButton as styles;
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[component]
pub fn NagbarButton(
    children: Node,
    on_click: Callback<()>,
    class_name: Option<Str>,
    disabled: bool,
    submitting: bool,
    #[default(ButtonVariant::Inverted)] variant: ButtonVariant,
) -> Node {
    jsx! {
        <Button variant={variant} superCompact={true} fitContent={true} className={cx![styles::button, class_name]}
            onClick={move || on_click.call(())} disabled={disabled} submitting={submitting} data-flx="app.nagbar-button.button.click">
            {children}
        </Button>
    }
}
