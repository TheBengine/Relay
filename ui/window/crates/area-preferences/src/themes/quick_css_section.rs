// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/QuickCssSection.tsx

use super::commands::open_quick_css_editor;
use crate::set;
use base::{texts, tr};
use css::ThemesTab as styles;
use icons::FileCssIcon;
use shared::confirm_modal::ConfirmModal;
use state::input::input_keybind::{input_keybind, platform};
use state::input::keybind_commands::KeybindCommand;
use state::input::keybind_utils::format_key_combo;
use ui::commands::modal_commands;
use ui::components::form::Switch;
use ui::dialogs::shared::SettingsSection;
use ui::Button;
use ui_base::accessibility::accessibility;
use ui_base::theme::{rem_from_px, theme_profile};
use view::prelude::*;

fn change_sync(on: bool) {
    if !on {
        set!(custom_theme_css_sync_across_devices: false);
        return;
    }
    modal_commands::push(|| {
        let sync = |_| {
            set!(custom_theme_css_sync_across_devices: true);
            None
        };
        jsx! {
            <ConfirmModal title={tr!("Sync custom CSS?")}
                description={tr!("Only the CSS text is synced across devices. Uploaded assets, desktop file references, fonts, and media stay on this device.")}
                primaryText={tr!("Sync CSS text")} secondaryText={texts::CANCEL} onPrimary={sync} />
        }
    });
}

fn shortcut(command: KeybindCommand) -> Option<String> {
    let combos = input_keybind().get_active_combos_for_action(command);
    combos.first().map(|combo| format_key_combo(combo, platform().mac))
}

#[component]
pub fn QuickCssSection() -> Node {
    let css = theme_profile().custom_theme_css().filter(|css| !css.trim().is_empty());
    let size = match css.map(|css| css.split('\n').count()) {
        None => tr!("You haven't written any quick CSS yet."),
        Some(1) => tr!("1 line of quick CSS."),
        Some(lines) => tr!("{lines} lines of quick CSS.", lines = lines),
    };
    let icon = jsx! { <FileCssIcon size={rem_from_px(18.0)} data-flx="theme-settings.quick-css-section.file-css-icon" /> };
    jsx! {
        <SettingsSection id="quick-css" title={tr!("Quick CSS")}
            description={tr!("Write your own CSS to change anything in the app. The editor stays open while you use the app, and your CSS never applies to the editor itself, so you can always fix CSS that breaks the app.")}>
            <div className={styles::stack} data-flx="theme-settings.quick-css-section.stack">
                <p className={styles::note} data-flx="theme-settings.quick-css-section.note">{size}</p>
                {shortcut(KeybindCommand::SystemOpenThemeStudioPopout).map(|shortcut| jsx! {
                    <p className={styles::note} data-flx="theme-settings.quick-css-section.open-hint">
                        {tr!("Press {shortcut} anywhere in the app to open the editor.", shortcut = shortcut)}
                    </p>
                })}
                {shortcut(KeybindCommand::SystemToggleCustomCss).map(|shortcut| jsx! {
                    <p className={styles::note} data-flx="theme-settings.quick-css-section.turn-off-hint">
                        {tr!("If your CSS breaks the app, press {shortcut} to turn it off.", shortcut = shortcut)}
                    </p>
                })}
                <div data-flx="theme-settings.quick-css-section.div">
                    <Button fitContent leftIcon={icon} onClick={|| open_quick_css_editor(None)}
                        data-flx="theme-settings.quick-css-section.button.open-quick-css-editor">{tr!("Open quick CSS editor")}</Button>
                </div>
            </div>
            <Switch label={tr!("Sync custom CSS across devices")}
                description={tr!("Only the CSS text is synced. Uploaded assets and local file references stay on this device.")}
                value={accessibility().custom_theme_css_sync_across_devices()} onChange={change_sync}
                data-flx="theme-settings.quick-css-section.switch.sync-change" />
        </SettingsSection>
    }
}
