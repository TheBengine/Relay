// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/AssetsSection.tsx

use super::{counted, report, said_done, use_file_field};
use base::tr;
use css::ThemesTab as styles;
use icons::{CopyIcon, TrashIcon, UploadSimpleIcon};
use ui::commands::text_copy_commands::write_clipboard_text;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant, FocusRing};
use ui_base::theme::{create_theme_asset_reference, rem_from_px, theme_library};
use view::prelude::*;
use view::web::File;

fn copy_reference(reference: Str) {
    view::spawn(async move {
        match write_clipboard_text(&reference).await {
            Ok(()) => said_done(tr!("Reference copied.")),
            Err(_) => show_generic_error_modal(None, tr!("We couldn't copy that reference.")),
        }
    });
}

fn upload(files: Vec<File>) {
    view::spawn(async move {
        let count = files.len();
        match theme_library().upload_assets(files).await {
            Ok(()) => said_done(tr!("Uploaded {assets}.", assets = counted(count, "theme asset", "theme assets"))),
            Err(failed) => report(failed),
        }
    });
}

fn asset_row(id: &Str, name: &Str) -> Node {
    let (id, name) = (id.clone(), name.clone());
    let reference: Str = create_theme_asset_reference(&name).into();
    let copy = with!((reference) move || copy_reference(reference.clone()));
    let delete = with!((id) move || {
        let id = id.clone();
        view::spawn(async move { if let Err(failed) = theme_library().delete_asset(&id).await { report(failed) } });
    });
    jsx! {
        <div key={id.clone()} className={styles::row} data-flx="theme-settings.assets-section.asset-row.row">
            <div className={styles::rowText} data-flx="theme-settings.assets-section.asset-row.row-text">
                <span className={styles::rowLabel} data-flx="theme-settings.assets-section.asset-row.row-label">{&name}</span>
                <span className={styles::rowMeta} data-flx="theme-settings.assets-section.asset-row.row-meta">{&reference}</span>
            </div>
            <div className={styles::rowControls} data-flx="theme-settings.assets-section.asset-row.row-controls">
                <FocusRing offset={-2.0}>
                    <button type="button" className={styles::iconButton} aria-label={tr!("Copy reference for {fileName}", fileName = &name)}
                        onClick={copy} data-flx="theme-settings.assets-section.asset-row.icon-button.copy">
                        <CopyIcon size={rem_from_px(18.0)} data-flx="theme-settings.assets-section.asset-row.copy-icon" />
                    </button>
                </FocusRing>
                <FocusRing offset={-2.0}>
                    <button type="button" className={cx![styles::iconButton, styles::iconButtonDanger]}
                        aria-label={tr!("Delete {fileName}", fileName = &name)} onClick={delete}
                        data-flx="theme-settings.assets-section.asset-row.icon-button.delete">
                        <TrashIcon size={rem_from_px(18.0)} data-flx="theme-settings.assets-section.asset-row.trash-icon" />
                    </button>
                </FocusRing>
            </div>
        </div>
    }
}

#[component]
pub fn AssetsSection() -> Node {
    let field = use_file_field("", true, "theme-settings.assets-section.input.upload.file", upload);
    let assets = theme_library().assets();
    let open = field.open;
    let icon = jsx! { <UploadSimpleIcon size={rem_from_px(16.0)} data-flx="theme-settings.assets-section.upload-simple-icon" /> };
    let rows: Vec<Node> = assets.iter().map(|asset| asset_row(&asset.id, &asset.name)).collect();
    jsx! {
        <SettingsSection id="assets" title={tr!("Assets")}
            description={tr!("Upload images and fonts to use in your CSS. Copy a file's reference and paste it into quick CSS or a theme.")}>
            <div className={styles::stack} data-flx="theme-settings.assets-section.stack">
                <div className={styles::subsectionHeader} data-flx="theme-settings.assets-section.subsection-header">
                    <h4 className={styles::subsectionTitle} data-flx="theme-settings.assets-section.subsection-title">{tr!("Uploaded assets")}</h4>
                    <div className={styles::subsectionActions} data-flx="theme-settings.assets-section.subsection-actions">
                        <Button variant={ButtonVariant::Secondary} small leftIcon={icon} onClick={move || open.run()}
                            data-flx="theme-settings.assets-section.button.click">{crate::said("Upload assets")}</Button>
                        {field.node}
                    </div>
                </div>
                {if rows.is_empty() {
                    jsx! { <p className={styles::note} data-flx="theme-settings.assets-section.note">{tr!("No assets yet")}</p> }
                } else {
                    jsx! { <div className={styles::list} data-flx="theme-settings.assets-section.list">{rows}</div> }
                }}
            </div>
            <div className={styles::stack} data-flx="theme-settings.assets-section.stack--2">
                <div className={styles::subsectionHeader} data-flx="theme-settings.assets-section.subsection-header--2">
                    <h4 className={styles::subsectionTitle} data-flx="theme-settings.assets-section.subsection-title--2">
                        {tr!("Local file references")}
                    </h4>
                </div>
                <p className={styles::note} data-flx="theme-settings.assets-section.note--2">{tr!("Available in the desktop app.")}</p>
            </div>
        </SettingsSection>
    }
}
