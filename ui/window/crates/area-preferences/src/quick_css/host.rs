// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssEditorHost.tsx

//! The editor where it was left last: in the panel or in a window of its own. Keeping that window on
//! top and asking before it closes are the desktop program's.

use super::panel::QuickCssEditorPanel;
use super::workspace::QuickCssWorkspace;
use crate::themes::commands::{close_quick_css_editor, flush_quick_css_writes};
use crate::themes::settings_state::{theme_settings, Placement};
use base::tr;
use ui::commands::toast_commands;
use ui_base::popout_window::{PopoutWindow, PopoutWindowCloseReason};
use ui_base::theme::{is_user_stylesheet, theme_library};
use view::prelude::*;
use view::web::{Element, VisibilityState, Window};

const EDITOR_WINDOW_WIDTH: u32 = 1100;
const EDITOR_WINDOW_HEIGHT: u32 = 760;

/// Another one for each Relay window that is open.
fn editor_window_name() -> Str {
    thread_local!(static NAME: Str = format!("quick_css_editor_{:08x}", (js_sys::Math::random() * f64::from(u32::MAX)) as u32).into());
    NAME.with(Clone::clone)
}

#[component]
fn QuickCssEditorWindow(generation: u32) -> Node {
    let theme = theme_library().theme(&theme_settings().file());
    let title = theme.map_or_else(|| tr!("Quick CSS"), |theme| theme.label().clone());
    let opened = |(window, _): (Window, u32)| theme_settings().set_window(window);
    let closed = |(generation, reason): (u32, PopoutWindowCloseReason)| {
        if reason == PopoutWindowCloseReason::Closed {
            return close_quick_css_editor(Some(generation));
        }
        if reason == PopoutWindowCloseReason::Blocked {
            toast_commands::error(tr!("Your browser blocked the editor window. Allow pop-ups for this site and try again."));
        }
        theme_settings().move_to(Placement::Panel, generation);
    };
    jsx! {
        <PopoutWindow windowKey={editor_window_name()} windowGeneration={generation} title={title} width={EDITOR_WINDOW_WIDTH}
            height={EDITOR_WINDOW_HEIGHT} onClosed={closed} onWindowOpened={opened} stylesheetExclude={|element: Element| is_user_stylesheet(&element)}>
            <QuickCssWorkspace />
        </PopoutWindow>
    }
}

#[component]
pub fn QuickCssEditorHost() -> Node {
    let placement = theme_settings().placement();
    let generation = theme_settings().generation();
    use_effect((), || {
        let hide = |_: web::Event| {
            flush_quick_css_writes();
            if let Some(window) = theme_settings().window() {
                let _ = window.close();
            }
        };
        let visibility = |_: web::Event| {
            if dom::document().visibility_state() == VisibilityState::Hidden {
                flush_quick_css_writes();
            }
        };
        (Listener::new(&dom::window(), "pagehide", hide), Listener::new(&dom::document(), "visibilitychange", visibility))
    });
    match placement {
        Some(Placement::Panel) => jsx! { <QuickCssEditorPanel key={generation}><QuickCssWorkspace /></QuickCssEditorPanel> },
        Some(Placement::Window) => jsx! { <QuickCssEditorWindow key={generation} generation={generation} /> },
        None => Node::Empty,
    }
}
