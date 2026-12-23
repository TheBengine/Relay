// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssFiles.tsx (`ThemeFile`)

//! The CSS of a saved theme. Themes that follow a file on the computer are the desktop program's.

use super::editor::{CachedState, QuickCssEditor};
use super::files::write_delay_for;
use super::preferences::preferences;
use super::state_cache::read_cached_editor_state;
use crate::themes::settings_state::theme_settings;
use base::tr;
use icons::FloppyDiskIcon;
use shared::theme_settings::applied_css;
use std::rc::Rc;
use ui::action_menu::context_menu::CheckboxItem;
use ui::action_menu::MenuGroup;
use ui::commands::toast_commands;
use ui::Button;
use ui_base::theme::{
    rem_from_px, set_theme_enabled, theme_library, theme_profile, upsert_theme_css_header, ThemeLibraryTheme, ThemeMetadata, ThemePreview,
};
use view::prelude::*;

/// The text with the theme's name and the like at its top as they are now.
fn with_header(css: &str, theme: &ThemeLibraryTheme) -> Str {
    let metadata = ThemeMetadata {
        name: theme.name.clone(),
        description: theme.description.clone(),
        author: theme.author.clone(),
        version: theme.version.clone(),
        tags: theme.tags.clone(),
    };
    upsert_theme_css_header(css, &metadata).into()
}

#[component]
pub fn ThemeFile(theme: Rc<ThemeLibraryTheme>, file_picker: Node) -> Node {
    let id = theme.id.clone();
    let saved = theme.css.clone();
    let cache_key: Str = format!("theme:{id}").into();
    let cached = use_memo((), || read_cached_editor_state(&cache_key, &saved).map(CachedState));
    let draft = use_state(|| cached.as_ref().map_or_else(|| saved.clone(), |cached| cached.0.doc.clone()));
    let saving = use_state(|| false);
    let css = draft.get();
    let dirty = css != saved;
    let saved_ref = use_ref(|| saved.clone());
    // Its details were changed elsewhere, or it was saved.
    use_effect((id.clone(), theme.updated_at.to_bits()), with!((theme) move || {
        let previous = saved_ref.replace(theme.css.clone());
        let now = draft.get();
        let next = if now == previous || now == theme.css { theme.css.clone() } else { with_header(&now, &theme) };
        if next != now {
            draft.set(next);
        }
    }));
    use_effect(dirty, move || theme_settings().dirty.set(dirty));
    use_effect(id.clone(), || || {
        theme_settings().dirty.set(false);
        theme_profile().set_preview(None);
    });
    let live = preferences().live_preview;
    let enabled = theme_profile().enabled_theme_ids().contains(&id);
    let previewing = enabled && dirty && live;
    use_effect((previewing, css.clone(), id.clone()), with!((id, css) move || {
        if !previewing {
            theme_profile().set_preview(None);
            return None;
        }
        Some(Timer::after(write_delay_for(&css), move || {
            theme_profile().set_preview(Some(ThemePreview { id: id.clone(), css: css.clone() }));
        }))
    }));
    let save = with!((id) move || {
        if !dirty || saving.get() {
            return;
        }
        saving.set(true);
        let (id, css) = (id.clone(), draft.get());
        view::spawn(async move {
            theme_library().update_theme_details(&id, |theme| theme.css = css).await;
            toast_commands::success(tr!("Theme saved."));
            saving.set(false);
        });
    });
    let menu = with!((id) move |_: Callback| {
        let checked = theme_profile().enabled_theme_ids().contains(&id);
        let switch = with!((id) move |on: bool| set_theme_enabled(&id, on));
        jsx! {
            <MenuGroup data-flx="theme-settings.quick-css-files.theme-file.menu">
                <CheckboxItem checked={checked} onCheckedChange={switch} data-flx="theme-settings.quick-css-files.theme-file.menu-enabled">
                    {tr!("Use this theme")}
                </CheckboxItem>
            </MenuGroup>
        }
    });
    let preview_status = if applied_css().custom_css_off() {
        Some(tr!("Custom CSS is off."))
    } else if !enabled {
        Some(tr!("Turn this theme on to see your changes in the app."))
    } else if live {
        Some(tr!("Changes show in the app as you type. Select \"Save theme\" to keep them."))
    } else {
        dirty.then(|| tr!("Unsaved changes"))
    };
    let icon = jsx! {
        <FloppyDiskIcon size={rem_from_px(16.0)} data-flx="theme-settings.quick-css-editor-window.theme-file.floppy-disk-icon" />
    };
    let button = jsx! {
        <Button small leftIcon={icon} disabled={!dirty} submitting={saving.get()} onClick={save.clone()}
            data-flx="theme-settings.quick-css-editor-window.theme-file.button.save">{crate::said("Save theme")}</Button>
    };
    jsx! {
        <QuickCssEditor label={tr!("Theme CSS")} value={css} onChange={move |(text, _): (Str, bool)| draft.set(text)} onSave={save}
            cacheKey={cache_key} cached={cached} readStoredCss={move |()| saved.clone()} filePicker={file_picker} primaryAction={button}
            menu={menu} previewStatus={preview_status} />
    }
}
