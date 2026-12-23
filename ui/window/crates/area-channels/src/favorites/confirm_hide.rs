// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/FavoritesCommands.tsx

use base::tr;
use state::slots::ConfirmHideFavorites;
use ui::commands::modal_commands;
use ui::dialogs::ConfirmModal;
use ui::i18n::Trans;
use ui::utils::{work, Work};
use ui::ButtonVariant;
use view::prelude::*;

/// For `slots::CONFIRM_HIDE_FAVORITES`.
pub fn open(asked: ConfirmHideFavorites) {
    let hide = Callback::new(move |_: bool| -> Work {
        (asked.on_primary)();
        work(async {})
    });
    let path = asked.settings_path;
    modal_commands::push(move || {
        let description = jsx! {
            <div data-flx="messaging.favorites-commands.confirm-hide-favorites.div">
                <Trans>
                    "This will hide all favourites-related UI elements including buttons and menu items. Your existing favourites will be preserved and can be re-enabled any time from "
                    <strong data-flx="messaging.favorites-commands.confirm-hide-favorites.strong">{path.clone()}</strong>
                    "."
                </Trans>
            </div>
        };
        jsx! {
            <ConfirmModal title={tr!("Hide favourites")} description={description} primaryText={tr!("Hide favourites")}
                primaryVariant={ButtonVariant::Danger} onPrimary={hide.clone()} />
        }
    });
}
