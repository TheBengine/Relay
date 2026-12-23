// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssEditor.tsx (`ColorSwatchPicker`)

use super::code::buffer::{Change, Kind};
use super::code::commands::Edit;
use super::code::view::After;
use super::color_format::{format_css_color, parse_css_color, to_hex_alpha};
use super::status_bar::EditorHandle;
use super::variable_info::supports_color;
use base::tr;
use css::QuickCssEditor as styles;
use std::ops::Range;
use ui::color_picker::ColorPickerPopover;
use ui::components::form::Input;
use ui_base::floating::Placement;
use ui_base::popover::{PopoutAnimation, PopoutDefinition, PopoutRender};
use ui_base::state::popouts;
use view::prelude::*;

const COLOR_PICKER_POPOUT_KEY: &str = "quick-css-editor-color-picker";

#[component]
fn ColorSwatchPicker(editor: EditorHandle, from: usize, value: Str, on_close: Callback) -> Node {
    let at = use_ref(|| from..from + value.len());
    let color = use_state(|| parse_css_color(&value));
    let text = use_state(|| value.clone());
    let write = with!((editor) move |next: Str| {
        let Range { start, end } = at.get();
        if editor.0.text().get(start..end).is_none() {
            return;
        }
        let changes = vec![Change::new(start, end, &*next)];
        editor.0.apply(Edit { changes, selection: None, kind: Kind::Other }, After::default());
        at.set(start..start + next.len());
        text.set(next);
    });
    let commit = with!((write) move || {
        let typed = text.get();
        let typed = typed.trim();
        let now = editor.0.text();
        if now.get(at.get()) == Some(typed) || !supports_color(typed) {
            return;
        }
        if let Some(parsed) = parse_css_color(typed) {
            color.set(Some(parsed));
        }
        write(typed.to_owned().into());
    });
    let pick = with!((write, value) move |hex: Str| {
        if let Some(parsed) = parse_css_color(&hex) {
            color.set(Some(parsed));
            write(format_css_color(parsed, &value).into());
        }
    });
    let reset = move || {
        write(value.clone());
        on_close.run();
    };
    let key_down = with!((commit) move |event: KeyboardEvent| {
        if event.key() == "Enter" {
            event.prevent_default();
            commit();
        }
    });
    jsx! {
        <div className={styles::popoutSurface} data-flx="theme-settings.quick-css-editor.color-swatch-picker.surface">
            <ColorPickerPopover color={color.get().map_or("#000000ff".to_owned(), to_hex_alpha)} showAlpha onChange={pick} onReset={reset}>
                <Input className={styles::colorValueInput} value={text.get()} dir="ltr" spellCheck={false} aria-label={tr!("Colour value")}
                    onChange={move |event: AnyEvent| text.set(event.value().into())} onBlur={commit} onKeyDown={key_down}
                    data-flx="theme-settings.quick-css-editor.color-swatch-picker.value" />
            </ColorPickerPopover>
        </div>
    }
}

pub fn open_color_picker(editor: EditorHandle, range: Range<usize>, anchor: &HtmlElement) {
    let value: Str = editor.0.text()[range.clone()].to_owned().into();
    let from = range.start;
    let render = with!((editor) move |render: PopoutRender| jsx! {
        <ColorSwatchPicker editor={editor.clone()} from={from} value={&value} onClose={render.on_close} />
    });
    popouts().open(PopoutDefinition {
        keep_open_on_target_unmount: true,
        should_auto_update: false,
        animation_type: PopoutAnimation::None,
        return_focus_on_close: false,
        on_close: Some(Callback::new(move |()| editor.0.focus())),
        ..PopoutDefinition::new(COLOR_PICKER_POPOUT_KEY, Placement::BOTTOM_START, anchor, render)
    });
}
pub fn close_color_picker() {
    popouts().request_close(&COLOR_PICKER_POPOUT_KEY.into());
}
