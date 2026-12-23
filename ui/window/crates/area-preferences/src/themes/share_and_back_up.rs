// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/ShareAndBackUpSection.tsx and hooks/useCurrentAccountLabels.ts

//! Relay has no links to themes, so of "Share and back up" only the latter is here.

use super::{counted, report, said_done, use_file_field};
use base::{texts, tr};
use css::ThemesTab as styles;
use shared::confirm_modal::ConfirmModal;
use state::user::nickname_utils::format_name_for_streamer_mode;
use state::{runtime_config, users};
use ui::commands::modal_commands;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use ui_base::theme::{set_custom_theme_css, theme_library};
use view::prelude::*;
use view::web::{File, Url};
use wasm_bindgen_futures::JsFuture;

fn action_row(title: Str, description: Str, control: Node) -> Node {
    jsx! {
        <div className={styles::row} data-flx="theme-settings.share-and-back-up-section.action-row.row">
            <div className={styles::rowText} data-flx="theme-settings.share-and-back-up-section.action-row.row-text">
                <span className={styles::rowLabel} data-flx="theme-settings.share-and-back-up-section.action-row.row-label">{title}</span>
                <span className={styles::rowDescription} data-flx="theme-settings.share-and-back-up-section.action-row.row-description">
                    {description}
                </span>
            </div>
            <div className={styles::rowControls} data-flx="theme-settings.share-and-back-up-section.action-row.row-controls">{control}</div>
        </div>
    }
}

fn export_library() {
    view::spawn(async {
        match theme_library().build_export_payload(&[]).await {
            Ok(payload) => {
                let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
                shared::save_text::save_text_file(&text, "relay-theme-library.json".into(), "application/json;charset=utf-8");
            }
            Err(failed) => report(failed),
        }
    });
}

fn import_library(files: Vec<File>) {
    let Some(file) = files.into_iter().next() else { return };
    view::spawn(async move {
        let text = JsFuture::from(file.text()).await.map(|text| text.as_string().unwrap_or_default());
        let imported = match text {
            Ok(text) => theme_library().import_export_payload(&text).await,
            Err(failed) => Err(failed),
        };
        match imported {
            Ok((themes, assets)) => {
                let (themes, assets) = (counted(themes, "theme", "themes"), counted(assets, "asset", "assets"));
                said_done(tr!("Imported {themes} and {assets}.", themes = themes, assets = assets));
            }
            Err(_) => show_generic_error_modal(None, tr!("We couldn't import that theme library file.")),
        }
    });
}

fn ask_to_reset(description: Str) {
    modal_commands::push(move || {
        let reset = |_| {
            set_custom_theme_css(None);
            view::spawn(async { if let Err(failed) = theme_library().reset().await { report(failed) } });
            None
        };
        jsx! {
            <ConfirmModal title={tr!("Reset custom theme data?")} description={&description} primaryText={tr!("Reset data")}
                primaryVariant={ButtonVariant::Danger} secondaryText={texts::CANCEL} onPrimary={reset} />
        }
    });
}

#[component]
pub fn ShareAndBackUpSection() -> Node {
    let field = use_file_field(
        ".json,application/json,text/plain",
        false,
        "theme-settings.share-and-back-up-section.input.import-library.file",
        import_library,
    );
    let username = users().current_user().map(|user| format_name_for_streamer_mode(&user.username)).unwrap_or_default();
    let instance = Url::new(&runtime_config().web_app_endpoint()).map(|url| url.host()).unwrap_or_default();
    let reset_description = tr!(
        "Deletes the quick CSS for {username} on {instanceName}, and every saved theme, asset and local file reference on this device.",
        username = username,
        instanceName = instance
    );
    let open = field.open;
    let input = field.node;
    let reset = with!((reset_description) move || ask_to_reset(reset_description.clone()));
    let small = |label: Str, flx: &'static str, danger: bool, click: Callback| {
        let variant = if danger { ButtonVariant::Danger } else { ButtonVariant::Secondary };
        jsx! {
            <Button variant={variant} small onClick={move || click.run()}
                data-flx={format!("theme-settings.share-and-back-up-section.button.{flx}")}>{label}</Button>
        }
    };
    let export = small(tr!("Export library"), "export-library", false, Callback::new(|()| export_library()));
    let import = small(tr!("Import library"), "click", false, open);
    let reset = small(tr!("Reset data"), "reset", true, Callback::new(move |()| reset()));
    jsx! {
        <SettingsSection id="share-and-back-up" title={tr!("Share and back up")}>
            <div className={styles::list} data-flx="theme-settings.share-and-back-up-section.list">
                {action_row(tr!("Export library"), tr!("Save all your themes and assets to one file."), export)}
                {action_row(tr!("Import library"), tr!("Add themes and assets from a library file."), jsx! { <>{import}{input}</> })}
                {action_row(tr!("Reset theme data"), reset_description, reset)}
            </div>
        </SettingsSection>
    }
}
