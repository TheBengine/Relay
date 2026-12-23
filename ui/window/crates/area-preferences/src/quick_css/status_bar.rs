// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssStatusBar.tsx

use super::code::view::{Editor, Status};
use super::shortcuts_modal::QuickCssShortcutsModal;
use base::tr;
use css::QuickCssEditor as styles;
use icons::KeyboardIcon;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui_base::hooks::{use_text_overflow, TextOverflow};
use ui_base::theme::rem_from_px;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

/// What the bar shows, so that only it is drawn again with each letter.
#[derive(Clone)]
pub struct EditorStatus(Rc<Obs<Status>>);
impl PartialEq for EditorStatus {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Default for EditorStatus {
    fn default() -> Self {
        Self(Rc::new(Obs::new(Status::default())))
    }
}
impl EditorStatus {
    pub fn get(&self) -> Status {
        self.0.get()
    }
    pub fn set(&self, status: Status) {
        if self.0.get_untracked() != status {
            self.0.set(status);
        }
    }
}

/// The code field once it is there.
#[derive(Clone)]
pub struct EditorHandle(pub Rc<Editor>);
impl PartialEq for EditorHandle {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
pub fn QuickCssStatusBar(editor: Option<EditorHandle>, status: EditorStatus, preview_status: Option<Str>) -> Node {
    let now = status.get();
    let preview_ref = use_ref(|| None::<HtmlElement>);
    let is_preview_cut = use_text_overflow(preview_ref, preview_status.as_deref(), TextOverflow::default());
    let size = tr!(
        "{lines, plural, one {# line} other {# lines}} and {characters, plural, one {# character} other {# characters}}",
        lines = now.lines,
        characters = now.characters
    );
    let does = |act: fn(&Editor)| with!((editor) move || if let Some(EditorHandle(editor)) = &editor { act(editor) });
    let count = |label: Str, count: usize, name: &str, severity: &'static str| jsx! {
        <button type="button" className={styles::statusButton} data-severity={(count > 0).then_some(severity)} onClick={does(Editor::open_problems)}
            data-flx={format!("theme-settings.quick-css-status-bar.{name}")}>{label}</button>
    };
    jsx! {
        <div className={styles::statusBar} data-flx="theme-settings.quick-css-status-bar.root">
            <Tooltip text={size} position={TooltipPosition::Top}>
                <button type="button" className={styles::statusButton} onClick={does(Editor::open_go_to_line)}
                    data-flx="theme-settings.quick-css-status-bar.position">
                    {tr!("Line {line}, column {column}", line = now.line, column = now.column)}
                </button>
            </Tooltip>
            {(now.selected > 0).then(|| jsx! {
                <span className={styles::statusText} data-flx="theme-settings.quick-css-status-bar.selected">
                    {tr!("{count, plural, one {# character selected} other {# characters selected}}", count = now.selected)}
                </span>
            })}
            {count(tr!("{count, plural, one {# error} other {# errors}}", count = now.errors), now.errors, "errors", "error")}
            {count(tr!("{count, plural, one {# warning} other {# warnings}}", count = now.warnings), now.warnings, "warnings", "warning")}
            <Tooltip text={preview_status.clone().filter(|_| is_preview_cut).unwrap_or_default()} position={TooltipPosition::Top}>
                <span ref={preview_ref} className={styles::statusPreview} role="status" data-flx="theme-settings.quick-css-status-bar.preview">
                    {preview_status}
                </span>
            </Tooltip>
            <Tooltip text={tr!("Keybinds")} position={TooltipPosition::Top}>
                <button type="button" className={cx![styles::statusButton, styles::statusIconButton]} aria-label={tr!("Keybinds")}
                    onClick={|| modal_commands::push(|| jsx! { <QuickCssShortcutsModal /> })}
                    data-flx="theme-settings.quick-css-status-bar.shortcuts">
                    <KeyboardIcon size={rem_from_px(18.0)} data-flx="theme-settings.quick-css-status-bar.keyboard-icon" />
                </button>
            </Tooltip>
        </div>
    }
}
