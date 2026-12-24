// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/ThemesTab.tsx and components/EditNextToAppButton.tsx

//! The Themes page. Relay's window is no desktop program to Fluxer, so what only that offers is not here:
//! its own theme beside the account's, a see-through window, theme files and folders that are followed on
//! the computer, and trusted sites.

mod assets;
mod base_theme;
mod colors_and_fonts;
pub mod commands;
pub(crate) mod css_variables;
pub mod editor_session;
mod quick_css_section;
pub mod settings_state;
mod share_and_back_up;
mod theme_details_modal;
pub mod token_groups;
mod token_row;
mod your_themes;

pub use assets::AssetsSection;
pub use base_theme::BaseThemeSection;
pub use colors_and_fonts::ColorsAndFontsSection;
pub use your_themes::YourThemesSection;

use base::tr;
use css::{TabInline, ThemesTab as styles};
use icons::PictureInPictureIcon;
use settings_state::EditorTab;
use ui::commands::toast_commands;
use ui::components::form::Input;
use ui::dialogs::shared::{SettingsTabContainer, SettingsTabContent};
use ui::{Button, ButtonVariant};
use ui_base::theme::{rem_from_px, theme_library};
use view::prelude::*;
use view::web::File;

/// `!inSettings`: these parts also stand in the quick CSS editor, which has no button that opens itself.
pub static IN_EDITOR: Context<bool> = Context::new(|| false);

fn use_theme_library() {
    use_effect((), || view::spawn(theme_library().init()));
}

#[component]
fn ThemesSections() -> Node {
    use_theme_library();
    jsx! {
        <>
            <BaseThemeSection />
            <YourThemesSection />
            <ColorsAndFontsSection />
            <AssetsSection />
            <share_and_back_up::ShareAndBackUpSection />
            <quick_css_section::QuickCssSection />
        </>
    }
}

#[component]
pub fn ThemesTab() -> Node {
    jsx! { <SettingsTabContainer><SettingsTabContent><ThemesSections /></SettingsTabContent></SettingsTabContainer> }
}
#[component]
pub fn ThemesInlineContent() -> Node {
    jsx! {
        <div className={TabInline::container} data-flx="theme-settings.themes-tab.themes-inline-content.div"><ThemesSections /></div>
    }
}

/// `EditNextToAppButton`
fn edit_next_to_app(tab: EditorTab) -> Node {
    jsx! { <EditNextToAppButton tab={tab} /> }
}
#[component]
fn EditNextToAppButton(tab: EditorTab) -> Node {
    if use_context(&IN_EDITOR) {
        return Node::Empty;
    }
    let icon = jsx! { <PictureInPictureIcon size={rem_from_px(16.0)} data-flx="theme-settings.edit-next-to-app-button.icon" /> };
    jsx! {
        <Button variant={ButtonVariant::Secondary} small leftIcon={icon} onClick={move || commands::open_quick_css_editor_tab(tab)}
            data-flx="theme-settings.edit-next-to-app-button.button">{tr!("Edit next to the app")}</Button>
    }
}

/// `"{count} theme file"`, or `"theme files"` when it is not one.
fn counted(count: usize, one: &str, other: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { other })
}

/// A hidden file field, and what opens it.
pub struct FileField {
    pub node: Node,
    pub open: Callback,
}
pub fn use_file_field(accept: &'static str, multiple: bool, data_flx: &'static str, chosen: impl Fn(Vec<File>) + 'static) -> FileField {
    let input = use_ref(|| None::<HtmlElement>);
    let change = move |event: AnyEvent| {
        let field: web::HtmlInputElement = event.current();
        let files = field.files().map(|files| (0..files.length()).filter_map(|at| files.get(at)).collect::<Vec<_>>());
        field.set_value("");
        if let Some(files) = files.filter(|files| !files.is_empty()) {
            chosen(files);
        }
    };
    let accept = (!accept.is_empty()).then_some(accept);
    let node = jsx! {
        <input ref={input} type="file" accept={accept} multiple={multiple} hidden onChange={change} aria-hidden="true" data-flx={data_flx} />
    };
    FileField { node, open: Callback::new(move |()| if let Some(input) = input.get() { input.click(); }) }
}

/// `toast_commands::success`, as the messages here say what went well.
fn said_done(text: impl Into<Str>) {
    toast_commands::success(text);
}
/// The source's promises nobody waits for: what failed stands in the console.
fn report(failed: wasm_bindgen::JsValue) {
    web::console::error_2(&"[ThemeSettings]".into(), &failed);
}

/// The search above a list.
fn search_field(value: Str, label: Str, icon: Node, data_flx: &'static str, change: impl Fn(Str) + 'static) -> Node {
    jsx! {
        <Input className={styles::searchInput} value={value} onChange={move |event: AnyEvent| change(event.value().into())}
            placeholder={&label} aria-label={&label} leftIcon={icon} data-flx={data_flx} />
    }
}
