// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popout_window/PopoutTitlebar.tsx
//
// Without what only Electron's windows without a frame have (its close
// button); Relay's windows have the system's own title bar.

use crate::focus_ring::FocusRing;
use crate::tooltip::{Tooltip, TooltipPosition};
use base::tr;
use css::PopoutTitlebar as styles;
use icons::{ArrowSquareInIcon, PushPinIcon, PushPinSlashIcon};
use view::prelude::*;

/// `NATIVE_TITLEBAR_CLASS.control`
const CONTROL: &str = "fluxer-native-titlebar__control";

#[component]
pub fn PopoutTitlebar(
    title: Str,
    #[default(true)] show_title: bool,
    is_always_on_top: bool,
    on_toggle_always_on_top: Option<Callback>,
    on_restore: Option<Callback>,
) -> Node {
    let pin_label: Str = if is_always_on_top { tr!("Remove from top") } else { tr!("Stay on top") }.into();
    let restore_label: Str = tr!("Pop back in").into();
    jsx! {
        <div role="group" className={styles::titlebar} data-platform={platform()} data-flx="voice.popout-titlebar.titlebar">
            {show_title.then(|| jsx! {
                <span className={styles::title} data-flx="voice.popout-titlebar.title">{title}</span>
            })}
            <div role="group" className={styles::actions} data-flx="voice.popout-titlebar.actions">
                {on_toggle_always_on_top.map(|toggle| jsx! {
                    <Tooltip text={&pin_label} position={TooltipPosition::Bottom}>
                        <FocusRing offset={-2} data-flx="voice.popout-titlebar.focus-ring.pin">
                            <button type="button" className={cx![CONTROL, (is_always_on_top, styles::actionButtonActive)]}
                                onClick={move || toggle.run()} aria-pressed={is_always_on_top} aria-label={&pin_label}
                                data-flx="voice.popout-titlebar.control-button.toggle-always-on-top">
                                {if is_always_on_top {
                                    jsx! { <PushPinSlashIcon weight="fill" data-flx="voice.popout-titlebar.pin-icon" /> }
                                } else {
                                    jsx! { <PushPinIcon weight="fill" data-flx="voice.popout-titlebar.pin-icon" /> }
                                }}
                            </button>
                        </FocusRing>
                    </Tooltip>
                })}
                {on_restore.map(|restore| jsx! {
                    <Tooltip text={&restore_label} position={TooltipPosition::Bottom}>
                        <FocusRing offset={-2} data-flx="voice.popout-titlebar.focus-ring.restore">
                            <button type="button" className={CONTROL} onClick={move || restore.run()}
                                aria-label={&restore_label} data-flx="voice.popout-titlebar.control-button.restore">
                                <ArrowSquareInIcon weight="bold" data-flx="voice.popout-titlebar.arrow-square-in-icon" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                })}
                {None::<Node>}
            </div>
        </div>
    }
}

/// `guessPlatform`.
fn platform() -> &'static str {
    let navigator = dom::window().navigator();
    let read = |on: &JsValue, name: &str| js_sys::Reflect::get(on, &name.into()).unwrap_or(JsValue::UNDEFINED);
    let hint = Some(read(&navigator, "userAgentData")).filter(JsValue::is_object);
    let hint = hint.and_then(|data| read(&data, "platform").as_string()).filter(|name| !name.is_empty());
    let name = hint.or_else(|| read(&navigator, "platform").as_string()).unwrap_or_default().to_lowercase();
    if name.starts_with("mac") || name.starts_with("darwin") {
        "macos"
    } else if name.starts_with("win") {
        "windows"
    } else if name.contains("linux") {
        "linux"
    } else {
        "unknown"
    }
}
