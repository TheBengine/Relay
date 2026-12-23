// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssFiles.tsx

//! The CSS tab: the quick CSS, or the theme that was chosen in the list of files.

use super::discard::confirm_discard_theme_changes;
use super::editor::{replace_all, CachedState, QuickCssEditor};
use super::preferences::preferences;
use super::state_cache::read_cached_editor_state;
use super::status_bar::EditorHandle;
use super::theme_file::ThemeFile;
use crate::themes::editor_session::read_opened_css;
use crate::themes::settings_state::{theme_settings, QUICK_CSS_EDITOR_FILE};
use crate::themes::use_file_field;
use base::{texts, tr};
use css::QuickCssWorkspace as styles;
use host::session::session;
use icons::{ArrowCounterClockwiseIcon, CopyIcon, DownloadSimpleIcon, EraserIcon, PlayIcon, ShareNetworkIcon, UploadSimpleIcon};
use shared::confirm_modal::ConfirmModal;
use shared::theme_settings::applied_css;
use std::cell::RefCell;
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::combobox::{Combobox, ComboboxDensity, ComboboxOption};
use ui::commands::text_copy_commands::write_clipboard_text;
use ui::commands::{modal_commands, toast_commands};
use ui::dialogs::alerts::show_generic_error_modal;
use ui::{Button, ButtonVariant};
use ui_base::accessibility::normalize_custom_theme_css;
use ui_base::theme::{rem_from_px, set_custom_theme_css, theme_library, theme_profile};
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;
use view::web::File;
use wasm_bindgen_futures::JsFuture;

const WRITE_DELAY_MS: usize = 200;
const WRITE_DELAY_STEP_MS: usize = 100;
const WRITE_DELAY_STEP_CHARS: usize = 50 * 1024;

/// Longer for a long text, which takes the window longer.
pub fn write_delay_for(css: &str) -> i32 {
    (WRITE_DELAY_MS + css.len() / WRITE_DELAY_STEP_CHARS * WRITE_DELAY_STEP_MS) as i32
}
fn current_account() -> Option<Str> {
    untracked(|| session().account_key())
}

/// What was typed and is not stored yet.
#[derive(Default)]
struct Waiting {
    write: RefCell<Option<(Option<Str>, Option<Str>)>>,
    timer: RefCell<Option<Timer>>,
}
impl Waiting {
    fn flush(&self) {
        let timer = self.timer.take();
        let Some((account, css)) = self.write.take() else { return };
        if account == current_account() && css != untracked(|| theme_profile().custom_theme_css()) {
            set_custom_theme_css(css);
        }
        // It can be the one that runs this.
        view::queue_microtask(move || drop(timer));
    }
    fn put(self: &Rc<Self>, css: &Str, immediate: bool) {
        self.write.replace(Some((current_account(), normalize_custom_theme_css(Some(css.clone())))));
        if immediate {
            return self.flush();
        }
        let this = self.clone();
        self.timer.replace(Some(Timer::after(write_delay_for(css), move || this.flush())));
    }
}

fn ask_to_clear(clear: Callback) {
    modal_commands::push(move || {
        let clear = clear.clone();
        let sure = move |_| {
            clear.run();
            None
        };
        jsx! {
            <ConfirmModal title={tr!("Clear quick CSS?")}
                description={tr!("This removes all of your quick CSS, including colour and font changes. Saved themes are not affected.")}
                primaryText={tr!("Clear")} primaryVariant={ButtonVariant::Danger} secondaryText={texts::CANCEL} onPrimary={sure} />
        }
    });
}
fn copy(css: Str) {
    view::spawn(async move {
        match write_clipboard_text(&css).await {
            Ok(()) => drop(toast_commands::success(tr!("Quick CSS copied to clipboard."))),
            Err(_) => show_generic_error_modal(None, tr!("We couldn't copy that.")),
        }
    });
}

macro_rules! menu_icon {
    ($icon:ident) => {
        jsx! { <$icon size={rem_from_px(16.0)} data-flx="theme-settings.quick-css-files.quick-css-file.menu-icon" /> }
    };
}

#[component]
fn QuickCssFile(source_key: Str, file_picker: Node) -> Node {
    let stored = theme_profile().custom_theme_css();
    let stored_text = stored.clone().unwrap_or_default();
    let cached = use_memo((), || read_cached_editor_state(&source_key, &stored_text).map(CachedState));
    let draft = use_state(|| cached.as_ref().map_or_else(|| stored_text.clone(), |cached| cached.0.doc.clone()));
    let opened = use_memo((), || read_opened_css(&source_key, &stored_text));
    let editor_ref = use_ref(|| None::<EditorHandle>);
    let waiting = use_memo((), Rc::<Waiting>::default);
    use_effect((), with!((waiting) move || {
        let flush: Rc<dyn Fn()> = Rc::new(with!((waiting) move || waiting.flush()));
        theme_settings().set_write_flusher(Some(flush.clone()));
        move || {
            waiting.flush();
            theme_settings().forget_write_flusher(&flush);
        }
    }));
    let last_stored = use_ref(|| stored.clone());
    use_effect(stored.clone(), with!((waiting, stored) move || {
        let previous = last_stored.replace(stored.clone());
        if waiting.write.borrow().is_some() {
            return;
        }
        // Changed elsewhere, such as with the colours: only while nothing else was typed.
        let now = normalize_custom_theme_css(Some(draft.get()));
        if now != stored && now == previous {
            draft.set(stored.unwrap_or_default());
        }
    }));
    let live = preferences().live_preview;
    let write = with!((waiting) move |next: Str, immediate: bool| {
        waiting.put(&next, immediate);
        draft.set(next);
    });
    let edit = with!((write) move |(next, immediate): (Str, bool)| {
        if untracked(preferences).live_preview { write(next, immediate) } else { draft.set(next) }
    });
    let replace = with!((write) move |next: Str| {
        if let Some(EditorHandle(editor)) = editor_ref.get() {
            replace_all(&editor, &next);
        }
        write(next, true);
    });
    let css = draft.get();
    let unapplied = normalize_custom_theme_css(Some(css.clone())) != stored;
    let apply = with!((write) move || write(draft.get(), true));
    use_effect(live, with!((apply) move || if live && unapplied { apply() }));

    let import = with!((replace) move |files: Vec<File>| {
        let Some(file) = files.into_iter().next() else { return };
        let replace = replace.clone();
        view::spawn(async move {
            match JsFuture::from(file.text()).await {
                Ok(text) => {
                    replace(text.as_string().unwrap_or_default().into());
                    toast_commands::success(tr!("Quick CSS replaced from {fileName}.", fileName = file.name()));
                }
                Err(_) => show_generic_error_modal(None, tr!("We couldn't read that CSS file.")),
            }
        });
    });
    let import = use_file_field(
        ".css,text/css,text/plain",
        false,
        "theme-settings.quick-css-editor-window.quick-css-file.input.import.file",
        import,
    );
    let (open_import, import_field) = (import.open, import.node);
    let menu = move |on_close: Callback| {
        let css = draft.get();
        let item = |label: Node, icon: Node, name: &str, danger: bool, disabled: bool, act: Callback| {
            let select = with!((on_close) move || {
                on_close.run();
                act.run();
            });
            jsx! {
                <MenuItem icon={icon} danger={danger} disabled={disabled} onClick={select}
                    data-flx={format!("theme-settings.quick-css-files.quick-css-file.menu-{name}")}>{label}</MenuItem>
            }
        };
        let does = |act: fn(Str)| Callback::new(move |()| act(draft.get()));
        let undo_all = Callback::new(with!((replace, opened) move |()| {
            replace(opened.clone());
            toast_commands::success(tr!("Quick CSS is back to how it was when you opened the editor."));
        }));
        let clear = Callback::new(with!((replace) move |()| {
            let replace = replace.clone();
            ask_to_clear(Callback::new(move |()| replace(Str::default())));
        }));
        jsx! {
            <>
                <MenuGroup data-flx="theme-settings.quick-css-files.quick-css-file.menu-file">
                    {item(crate::said("Import CSS"), menu_icon!(UploadSimpleIcon), "import", false, false, open_import.clone())}
                    {item(crate::said("Download"), menu_icon!(DownloadSimpleIcon), "download", false, false,
                        does(|css| shared::save_text::save_text_file(&css, "quick.css".into(), "text/css;charset=utf-8")))}
                    {item(crate::said("Copy"), menu_icon!(CopyIcon), "copy", false, false, does(copy))}
                    {item(crate::said("Share"), menu_icon!(ShareNetworkIcon), "share", false, false, does(crate::shared_theme::share_theme))}
                </MenuGroup>
                <MenuGroup data-flx="theme-settings.quick-css-files.quick-css-file.menu-reset">
                    {item(tr!("Undo all changes").into_node(), menu_icon!(ArrowCounterClockwiseIcon), "undo-all", false, css == opened, undo_all)}
                    {item(tr!("Clear").into_node(), menu_icon!(EraserIcon), "clear", true, css.trim().is_empty(), clear)}
                </MenuGroup>
            </>
        }
    };
    let preview_status = if applied_css().custom_css_off() {
        tr!("Custom CSS is off.")
    } else if live {
        tr!("Changes show in the app as you type.")
    } else if unapplied {
        tr!("Not applied yet")
    } else {
        tr!("Changes show in the app when you select \"Apply changes\".")
    };
    let button = (!live).then(|| {
        let icon = jsx! { <PlayIcon size={rem_from_px(16.0)} data-flx="theme-settings.quick-css-files.quick-css-file.play-icon" /> };
        jsx! {
            <Button small leftIcon={icon} disabled={!unapplied} onClick={apply.clone()}
                data-flx="theme-settings.quick-css-files.quick-css-file.button.apply">{tr!("Apply changes")}</Button>
        }
    });
    let read_stored = |()| untracked(|| theme_profile().custom_theme_css()).unwrap_or_default();
    jsx! {
        <>
            <QuickCssEditor label={tr!("Quick CSS editor")} value={css} onChange={edit} onSave={apply} cacheKey={source_key} cached={cached}
                readStoredCss={read_stored} editorRef={editor_ref} filePicker={file_picker} primaryAction={button} menu={menu}
                previewStatus={preview_status} />
            {import_field}
        </>
    }
}

#[component]
pub fn QuickCssFiles() -> Node {
    let file = theme_settings().file();
    let theme = theme_library().theme(&file);
    let is_gone = theme.is_none() && *file != *QUICK_CSS_EDITOR_FILE && theme_library().is_hydrated();
    use_effect(is_gone, move || if is_gone { theme_settings().set_file(QUICK_CSS_EDITOR_FILE.into()) });
    use_effect((), || {
        theme_settings().set_file_request_handler(Some(Callback::new(|file: Str| {
            if theme_settings().dirty.get_untracked() {
                confirm_discard_theme_changes(move || theme_settings().set_file(file.clone()));
            } else {
                theme_settings().set_file(file);
            }
        })));
        || theme_settings().set_file_request_handler(None)
    });
    let themes = theme_library().themes();
    let options: Vec<ComboboxOption> = std::iter::once(ComboboxOption::new(QUICK_CSS_EDITOR_FILE, tr!("Quick CSS")))
        .chain(themes.iter().map(|theme| ComboboxOption::new(theme.id.clone(), theme.label().clone()))).collect();
    let is_searchable = options.len() > 8;
    let choose = |file: Option<Str>| if let Some(file) = file { theme_settings().request_file(file) };
    let files = jsx! {
        <Combobox className={styles::fileCombobox} aria-label={tr!("File")} value={file} options={options} onChange={choose}
            isSearchable={is_searchable} density={ComboboxDensity::Compact}
            data-flx="theme-settings.quick-css-editor-window.file-combobox.request-editor-file" />
    };
    let (username, instance) = crate::account_labels();
    let files = if theme.is_some() {
        files
    } else {
        let about = tr!("This is the quick CSS of {username} on {instanceName}.", username = username, instanceName = instance);
        jsx! {
            <Tooltip text={about} position={TooltipPosition::Bottom}>
                <div className={styles::fileTooltipTarget} data-flx="theme-settings.quick-css-files.file-tooltip-target">{files}</div>
            </Tooltip>
        }
    };
    let picker = jsx! { <div className={styles::filePicker} data-flx="theme-settings.quick-css-editor-window.file-picker">{files}</div> };
    match theme {
        Some(theme) => jsx! { <ThemeFile key={&theme.id} theme={theme.clone()} filePicker={picker} /> },
        None => {
            let source_key = format!("quick-css:account:{}", session().account_key().unwrap_or_default());
            jsx! { <QuickCssFile key={&source_key} sourceKey={&source_key} filePicker={picker} /> }
        }
    }
}
