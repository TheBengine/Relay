// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/Nagbar.tsx
// and NativeDragRegion.tsx, whose `data-flx` always wins

use base::{texts, tr};
use css::Nagbar as styles;
use icons::{Weight, XIcon};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

#[component]
pub fn Nagbar(background_color: Str, text_color: Str, children: Node, on_dismiss: Option<Callback<()>>, dismissible: bool) -> Node {
    let on_dismiss = on_dismiss.filter(|_| dismissible);
    jsx! {
        <div className={cx![
                styles::nagbar,
                styles::nagbarDesktop,
                (on_dismiss.is_some(), styles::nagbarDismissible),
                css::NativeDragRegion::nativeDragRegion,
            ]}
            style={style! {
                "background-color" => background_color.clone(),
                "color" => text_color.clone(),
                "--nagbar-background-color" => background_color,
            }}
            data-flx="app.native-drag-region.native-drag-region-inner.native-drag-region">
            {children}
            {on_dismiss.map(|on_dismiss| jsx! {
                <FocusRing data-flx="app.nagbar.focus-ring">
                    <button type="button" className={styles::dismissButton} style={style! { "color" => text_color }}
                        aria-label={tr!(texts::CLOSE)} onClick={move || on_dismiss.call(())} data-flx="app.nagbar.dismiss-button">
                        <XIcon weight={Weight::Bold} className={styles::dismissIcon} data-flx="app.nagbar.dismiss-icon" />
                    </button>
                </FocusRing>
            })}
        </div>
    }
}
