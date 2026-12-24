// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/FavoritesWelcomeSection.tsx

use base::tr;
use css::FavoritesWelcomeSection as styles;
use icons::StarIcon;
use state::messaging::favorites_commands::confirm_hide_favorites;
use state::navigation::router_utils::transition_to;
use state::navigation::routes;
use state::runtime_config;
use std::rc::Rc;
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[component]
pub fn FavoritesWelcomeSection() -> Node {
    let disable = || confirm_hide_favorites(Some(Rc::new(|| transition_to(routes::ME))));
    let description = if runtime_config().direct_messages_disabled() {
        tr!("Your personal space for quick access to the channels you love. Press the star on any channel to add it here.")
    } else {
        tr!("Your personal space for quick access to channels, DMs, and groups you love. Press the star on any channel to add it here.")
    };
    jsx! {
        <div className={styles::welcomeSection} data-flx="expressions.favorites-welcome-section.welcome-section">
            <div className={styles::iconSection} data-flx="expressions.favorites-welcome-section.icon-section">
                <div className={styles::iconWrapper} data-flx="expressions.favorites-welcome-section.icon-wrapper">
                    <StarIcon className={styles::icon} weight="fill" data-flx="expressions.favorites-welcome-section.icon" />
                </div>
            </div>
            <div className={styles::contentSection} data-flx="expressions.favorites-welcome-section.content-section">
                <h1 className={styles::heading} data-flx="expressions.favorites-welcome-section.heading">{tr!("Welcome to favourites")}</h1>
                <p className={styles::description} data-flx="expressions.favorites-welcome-section.description">{description}</p>
                <p className={styles::tip} data-flx="expressions.favorites-welcome-section.tip">{tr!("Not for you? Turn it off any time.")}</p>
                <div className={styles::actionSection} data-flx="expressions.favorites-welcome-section.action-section">
                    <Button variant={ButtonVariant::Secondary} onClick={disable}
                        data-flx="expressions.favorites-welcome-section.button.disable-favorites">{tr!("Disable favourites")}</Button>
                </div>
            </div>
        </div>
    }
}
