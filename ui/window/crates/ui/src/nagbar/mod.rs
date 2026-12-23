// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/{Nagbar,NagbarButton,NagbarContent,NativeDragRegion}.tsx, NagbarTones.ts

//! A line across the top of the window.

use crate::{Button, ButtonVariant, FocusRing};
use base::tr;
use css::{Nagbar as styles, NagbarButton as button_styles, NagbarContent as content_styles};
use icons::{Weight, XIcon};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NagbarTone {
    pub background_color: &'static str,
    pub text_color: &'static str,
}
const fn on_white(background_color: &'static str) -> NagbarTone {
    NagbarTone { background_color, text_color: "#ffffff" }
}
impl NagbarTone {
    pub const NEUTRAL: Self = on_white("#4e5058");
    pub const MAINTENANCE: Self = on_white("#4285f4");
    pub const MAINTENANCE_SCHEDULED: Self = on_white("#1d4ed8");
    pub const MAINTENANCE_ACTIVE: Self = on_white("#9a3412");
    pub const MAINTENANCE_COMPLETED: Self = on_white("#166534");
    pub const BRAND: Self = Self { background_color: "var(--brand-primary)", text_color: "var(--text-on-brand-primary)" };
    pub const DANGER: Self = Self { background_color: "var(--status-danger)", text_color: "var(--text-on-dark)" };
    pub const ALERT: Self = on_white("#ea580c");
    pub const PREMIUM: Self = on_white("#f97316");
    pub const LEGAL: Self = on_white("#4338ca");
    pub const VOICE: Self = on_white("#15803d");
    pub const CRITICAL: Self = on_white("#b00000");
    pub const DEVELOPMENT: Self = Self { background_color: "#17231d", text_color: "#72e6a2" };
    pub const STREAMER: Self = on_white("#5865f2");
    pub const ENCODER: Self = on_white("#b45309");
}

/// With `on_dismiss` it has a cross at its end.
#[component]
pub fn Nagbar(tone: NagbarTone, children: Node, on_dismiss: Option<Callback<()>>) -> Node {
    let NagbarTone { background_color, text_color } = tone;
    let dismissible = on_dismiss.is_some().then_some(styles::nagbarDismissible);
    let class_name = cx![styles::nagbar, styles::nagbarDesktop, dismissible, css::NativeDragRegion::nativeDragRegion];
    jsx! {
        <div className={class_name}
            style={style! { "background-color" => background_color, "color" => text_color, "--nagbar-background-color" => background_color }}
            data-flx="app.native-drag-region.native-drag-region-inner.native-drag-region">
            {children}
            {on_dismiss.map(|on_dismiss| jsx! {
                <FocusRing>
                    <button type="button" className={styles::dismissButton} style={style! { "color" => text_color }} aria-label={tr!("Close")}
                        onClick={move || on_dismiss.run()} data-flx="app.nagbar.dismiss-button">
                        <XIcon weight={Weight::Bold} className={styles::dismissIcon} data-flx="app.nagbar.dismiss-icon" />
                    </button>
                </FocusRing>
            })}
        </div>
    }
}

#[component]
pub fn NagbarButton(
    children: Node,
    on_click: Callback<()>,
    class_name: Option<Str>,
    disabled: bool,
    submitting: bool,
    #[default(ButtonVariant::Inverted)] variant: ButtonVariant,
) -> Node {
    let class_name = match class_name {
        Some(more) => format!("{} {more}", button_styles::button).into(),
        None => Str::Static(button_styles::button),
    };
    jsx! {
        <Button variant={variant} superCompact fitContent className={class_name} onClick={move || on_click.run()} disabled={disabled}
            submitting={submitting} data-flx="app.nagbar-button.button.click">{children}</Button>
    }
}

#[component]
pub fn NagbarContent(message: Node, actions: Node) -> Node {
    jsx! {
        <div className={content_styles::container} data-flx="app.nagbar-content.container">
            <p className={content_styles::message} dir="auto" data-flx="app.nagbar-content.message">{message}</p>
            {(!actions.is_empty()).then(|| jsx! {
                <div className={content_styles::actions} data-flx="app.nagbar-content.actions">{actions}</div>
            })}
        </div>
    }
}
