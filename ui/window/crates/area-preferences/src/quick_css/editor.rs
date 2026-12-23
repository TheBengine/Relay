// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssEditor.tsx

//! The code field with its toolbar, outline and status bar, for the quick CSS and for a theme.

use super::code::buffer::{Buffer, Change, Kind, Selection};
use super::code::commands::Edit;
use super::code::view::{After, Command, Editor, Hooks, Options};
use super::color_swatch_picker::{close_color_picker, open_color_picker};
use super::editor_look::{is_light, set_editor_look};
use super::editor_settings::QuickCssEditorSettings;
use super::element_picker::{
    is_element_picker_active, start_element_picker, stop_element_picker, stop_element_picker_for, track_last_pointer,
};
use super::format::{format_css, same_place};
use super::outline_list::QuickCssOutline;
use super::preferences::preferences;
use super::state_cache::{write_cached_editor_state, CachedEditorState};
use super::status_bar::{EditorHandle, EditorStatus, QuickCssStatusBar};
use crate::themes::commands::{app_focus_before_editor, focus_quick_css_editor, register_quick_css_editor, OpenEditor};
use crate::themes::editor_session::register_live_editor_capture;
use crate::themes::settings_state::{theme_settings, EditorTab, FocusTarget};
use base::tr;
use css::QuickCssEditor as styles;
use icons::{CursorClickIcon, DotsThreeIcon, GearSixIcon, ListBulletsIcon, MagicWandIcon, MagnifyingGlassIcon};
use shared::theme_settings::applied_css;
use std::rc::Rc;
use ui::commands::{context_menu_commands, toast_commands};
use ui::keybind_hint::{format_key_hint_text, KeyCombo};
use ui_base::accessibility::accessibility;
use ui_base::floating::Placement;
use ui_base::popover::{PopoutAnimation, PopoutDefinition};
use ui_base::state::popouts;
use ui_base::theme::{rem_from_px, theme_library};
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

const HISTORY_SAVE_DELAY_MS: i32 = 2000;
const OUTLINE_BESIDE_MIN_WIDTH: i32 = 720;

/// How the rest of the window reaches the code field.
struct Reached(Rc<Editor>);
impl OpenEditor for Reached {
    fn insert(&self, text: &str) {
        self.0.insert(text);
    }
    fn revert(&self, css: &str) {
        self.0.set_text_from_outside(css);
    }
}

/// All of it is another text, as a step that can be undone.
pub fn replace_all(editor: &Editor, text: &str) {
    let now = editor.text();
    if now != text {
        let edit = Edit { changes: vec![Change::new(0, now.len(), text)], selection: None, kind: Kind::Other };
        editor.apply(edit, After { keep_view: true, ..After::default() });
    }
}

fn format(editor: &Editor) {
    let css = editor.text();
    if !editor.tree().problems.is_empty() {
        toast_commands::error(tr!("Fix the errors in your CSS before formatting it."));
        return;
    }
    let preferences = untracked(preferences);
    let formatted = format_css(&css, &preferences.indent(), preferences.tab_size as usize);
    if formatted != css {
        let cursor = same_place(&css, editor.selection().main().head, &formatted);
        let changes = vec![Change::new(0, css.len(), formatted)];
        editor.apply(Edit { changes, selection: Some(Selection::cursor(cursor)), kind: Kind::Other }, After::default());
    }
}

fn toggle_picker(editor: &Rc<Editor>, from_keyboard: bool) {
    if untracked(is_element_picker_active) {
        return stop_element_picker();
    }
    let parent = format_key_hint_text(&KeyCombo { key: "ArrowUp".into(), alt: true, ..KeyCombo::default() });
    let hint = tr!("Click an element to add its selector. {parentKey} picks its parent and Escape stops picking.", parentKey = parent);
    let start_at = if from_keyboard { app_focus_before_editor() } else { None };
    start_element_picker(editor, &hint, start_at, focus_quick_css_editor);
}

fn options(label: &Str) -> Options {
    let preferences = preferences();
    let complete = format_key_hint_text(&KeyCombo { key: " ".into(), ctrl: true, ..KeyCombo::default() });
    let pick = format_key_hint_text(&KeyCombo { key: "c".into(), ctrl_or_meta: true, shift: true, ..KeyCombo::default() });
    Options {
        label: label.clone(),
        placeholder: tr!(
            "Write CSS here. Press {completeKey} for suggestions, or {pickKey} to pick a part of the app.",
            completeKey = complete,
            pickKey = pick
        ),
        read_only: false,
        tab_size: preferences.tab_size as usize,
        with_tabs: preferences.indent_with_tabs,
        wrap: preferences.wrap_lines,
        line_numbers: preferences.line_numbers,
        complete_while_typing: preferences.complete_while_typing,
    }
}

#[component]
fn ToolButton(label: Str, icon: Node, on_click: Callback<MouseEvent>, pressed: Option<bool>) -> Node {
    jsx! {
        <Tooltip text={&label} position={TooltipPosition::Bottom}>
            <button type="button" className={cx![styles::toolButton, (pressed == Some(true)).then_some(styles::toolButtonPressed)]}
                aria-label={&label} aria-pressed={pressed} onClick={on_click} data-flx="theme-settings.quick-css-editor.tool-button.button">
                {icon}
            </button>
        </Tooltip>
    }
}
macro_rules! tool_icon {
    ($icon:ident) => {
        jsx! { <$icon size={rem_from_px(18.0)} weight="bold" data-flx="theme-settings.quick-css-editor.tool-button.icon" /> }
    };
}

fn open_settings(event: &MouseEvent) {
    let render = |_| jsx! {
        <div className={styles::popoutSurface} data-flx="theme-settings.quick-css-editor.settings-surface"><QuickCssEditorSettings /></div>
    };
    let target: HtmlElement = event.current();
    popouts().open(PopoutDefinition {
        animation_type: PopoutAnimation::None,
        ..PopoutDefinition::new("quick-css-editor-settings", Placement::BOTTOM_END, &target, render)
    });
}

#[component]
pub fn QuickCssEditor(
    label: Str,
    value: Str,
    /// The new text, and whether it is to be stored at once.
    on_change: Callback<(Str, bool)>,
    on_save: Callback,
    cache_key: Str,
    cached: Option<CachedState>,
    read_stored_css: Callback<(), Str>,
    /// Where the code field is put for the caller.
    editor_ref: Option<Ref<Option<EditorHandle>>>,
    file_picker: Node,
    primary_action: Node,
    /// The menu, with what closes it.
    menu: Callback<Callback, Node>,
    preview_status: Option<Str>,
) -> Node {
    let root_ref = use_ref(|| None::<HtmlElement>);
    let container_ref = use_ref(|| None::<HtmlElement>);
    let editor = use_state(|| None::<EditorHandle>);
    let status = use_memo((), EditorStatus::default);
    let outline_open = use_state(|| false);
    let outline_request = use_state(|| 0u32);
    let outline_beside = use_state(|| false);
    let on_change = use_latest(move |change| on_change.call(change));
    let read_stored_css = use_latest(move |()| read_stored_css.run());
    let open_outline = move || {
        outline_open.set(true);
        outline_request.update(|request| *request += 1);
    };
    let command = use_latest(move |command: Command| {
        let Some(EditorHandle(editor)) = editor.get() else { return };
        match command {
            Command::Save => on_save.run(),
            Command::Format => format(&editor),
            Command::Outline => open_outline(),
            Command::PickElement => toggle_picker(&editor, true),
        }
    });
    let options = options(&label);
    let (light, font_size) = (is_light(), preferences().font_size);
    let smooth = accessibility().use_smooth_scrolling();

    use_layout_effect((), with!((value, options, status) move || {
        let parent = container_ref.get()?;
        let CachedParts { buffer, scroll_top } = CachedParts::of(cached.as_ref(), &value);
        let history_timer = Rc::new(std::cell::RefCell::new(None::<Timer>));
        let capture = with!((history_timer, cache_key, read_stored_css) move || {
            history_timer.take();
            if let Some(EditorHandle(editor)) = editor.get() {
                write_cached_editor_state(&cache_key, read_stored_css.run(), &editor);
            }
        });
        let changed = with!((history_timer, capture) move |text: &str, immediate| {
            on_change.call((text.to_owned().into(), immediate));
            // Not from inside the timer it replaces.
            history_timer.replace(Some(Timer::after(HISTORY_SAVE_DELAY_MS, with!((capture) move || {
                let capture = capture.clone();
                view::queue_microtask(move || capture());
            }))));
        });
        let hooks = Hooks {
            changed: Box::new(changed),
            status: Box::new(with!((status) move |now| status.set(now))),
            command: Box::new(move |which| command.call(which)),
            pick_color: Box::new(move |range, anchor| {
                if let Some(editor) = editor.get() {
                    open_color_picker(editor, range, &anchor);
                }
            }),
            open_variable: Box::new(|name| {
                theme_settings().token_search.set(name.to_owned().into());
                theme_settings().tab.set(EditorTab::Colors);
                theme_settings().pending_focus.set(Some(FocusTarget::Tab));
            }),
        };
        let created = Editor::new(&parent, buffer, options, hooks);
        set_editor_look(&created.root(), light, font_size);
        created.scroller().set_scroll_top(scroll_top);
        status.set(created.status());
        let handle = EditorHandle(created.clone());
        editor.set(Some(handle.clone()));
        if let Some(editor_ref) = &editor_ref {
            editor_ref.set(Some(handle));
        }
        let pointer = track_last_pointer();
        let live = register_live_editor_capture(capture.clone());
        let open = register_quick_css_editor(Rc::new(Reached(created.clone())));
        Some(move || {
            drop((open, live, pointer));
            stop_element_picker_for(&created);
            capture();
            close_color_picker();
            if let Some(editor_ref) = &editor_ref {
                editor_ref.set(None);
            }
            created.close();
            editor.set(None);
        })
    }));

    let now = editor.get();
    use_effect((now.clone(), options.clone()), with!((now) move || {
        if let Some(EditorHandle(editor)) = now {
            editor.set_options(options);
        }
    }));
    use_effect((now.clone(), light, font_size, smooth), with!((now) move || {
        if let Some(EditorHandle(editor)) = now {
            set_editor_look(&editor.root(), light, font_size);
            let _ = editor.scroller().style().set_property("scroll-behavior", if smooth { "smooth" } else { "auto" });
        }
    }));
    use_effect((now.clone(), value.clone()), with!((now) move || {
        if let Some(EditorHandle(editor)) = now {
            if editor.text() != *value {
                editor.set_text_from_outside(&value);
            }
        }
    }));
    let wants_focus = theme_settings().pending_focus.get() == Some(FocusTarget::Editor);
    use_effect((now.clone(), wants_focus), with!((now) move || {
        let EditorHandle(editor) = now.filter(|_| wants_focus)?;
        Some(Frame::next(move |_| {
            let root = editor.root();
            if root.is_connected() && root.closest("[hidden]").ok().flatten().is_none() {
                theme_settings().pending_focus.set(None);
                editor.focus();
            }
        }))
    }));
    use_effect(now.clone(), with!((now) move || {
        let EditorHandle(editor) = now?;
        let about = || {
            let applied = applied_css();
            (applied.blocked_urls(), applied.css_rejected(), applied.missing_references(), theme_library().revision())
        };
        Some(rx::reaction(about, move |_, _| editor.lint_soon()))
    }));
    use_effect((), move || {
        let root = root_ref.get()?;
        Some(ResizeWatch::new(&[&root.clone()], move |_| {
            let beside = root.client_width() >= OUTLINE_BESIDE_MIN_WIDTH;
            if outline_beside.get() != beside {
                outline_beside.set(beside);
            }
        }))
    });

    let with_editor = |act: fn(&Rc<Editor>)| with!((now) move |_: MouseEvent| if let Some(EditorHandle(editor)) = &now { act(editor) });
    let beside = outline_beside.get();
    let is_outline_open = outline_open.get();
    let outline = now.clone().filter(|_| is_outline_open).map(|handle| {
        let close = with!((handle) move || {
            outline_open.set(false);
            handle.0.focus();
        });
        jsx! { <QuickCssOutline editor={handle} status={status.clone()} beside={beside} focusRequest={outline_request.get()} onClose={close} /> }
    });
    let more = move |event: MouseEvent| {
        let menu = menu.clone();
        context_menu_commands::open_from_element_bottom_right(&event, move |on_close: Callback| menu.call(on_close), Default::default());
    };
    let toggle_outline = move |_: MouseEvent| if outline_open.get() { outline_open.set(false) } else { open_outline() };
    jsx! {
        <div ref={root_ref} className={styles::root} data-flx="theme-settings.quick-css-editor.root">
            <div className={styles::toolbar} data-flx="theme-settings.quick-css-editor.toolbar">
                {file_picker}
                {primary_action}
                <div className={styles::tools} data-flx="theme-settings.quick-css-editor.tools">
                    <ToolButton label={tr!("Find and replace")} icon={tool_icon!(MagnifyingGlassIcon)} onClick={with_editor(|editor| editor.open_search())} />
                    <ToolButton label={tr!("Format")} icon={tool_icon!(MagicWandIcon)} onClick={with_editor(|editor| format(editor))} />
                    <ToolButton label={tr!("Pick an element")} icon={tool_icon!(CursorClickIcon)} pressed={is_element_picker_active()}
                        onClick={with_editor(|editor| toggle_picker(editor, false))} />
                    <ToolButton label={tr!("Outline")} icon={tool_icon!(ListBulletsIcon)} pressed={is_outline_open} onClick={toggle_outline} />
                    <ToolButton label={tr!("Editor settings")} icon={tool_icon!(GearSixIcon)} onClick={|event: MouseEvent| open_settings(&event)} />
                    <ToolButton label={tr!("More")} icon={tool_icon!(DotsThreeIcon)} onClick={more} />
                </div>
            </div>
            <div className={styles::notes} data-flx="theme-settings.quick-css-editor.notes" />
            <div className={cx![styles::body, if beside { styles::bodyBeside } else { styles::bodyStacked }]}
                data-flx="theme-settings.quick-css-editor.body">
                {outline}
                <div ref={container_ref} className={styles::editor} dir="ltr" data-flx="theme-settings.quick-css-editor.editor" />
            </div>
            <QuickCssStatusBar editor={now} status={status} previewStatus={preview_status} />
        </div>
    }
}

/// What was kept of the file from last time.
#[derive(Clone)]
pub struct CachedState(pub Rc<CachedEditorState>);
impl PartialEq for CachedState {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
struct CachedParts {
    buffer: Buffer,
    scroll_top: i32,
}
impl CachedParts {
    fn of(cached: Option<&CachedState>, value: &Str) -> Self {
        let scroll_top = cached.map_or(0, |cached| cached.0.scroll_top);
        let same = cached.filter(|cached| cached.0.doc == *value);
        let buffer = same.map_or_else(|| Buffer::new(value), |cached| Buffer::from_json(value, &cached.0.json));
        Self { buffer, scroll_top }
    }
}
