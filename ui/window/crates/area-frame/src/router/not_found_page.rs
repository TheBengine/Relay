// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/pages/NotFoundPage.tsx

use super::routes;
use crate::awaiting::user_area::product_name;
use crate::window::use_document_title;
use base::tr;
use css::NotFoundPage as styles;
use router::Link;
use ui::button::Button;
use view::prelude::*;

#[component]
pub fn NotFoundPage() -> Node {
    use_document_title(vec![tr!("Not found")]);
    let icon = state::runtime_config().app_public().branding.icon_url.clone();
    jsx! {
        <div className={styles::container} data-flx="app.not-found-page.container">
            {icon.map(|icon| jsx! { <img className={styles::icon} src={icon} alt={product_name()} data-flx="app.not-found-page.icon" /> })}
            <div className={styles::content} data-flx="app.not-found-page.content">
                <h1 className={styles::title} data-flx="app.not-found-page.title">{tr!("404: page not found")}</h1>
                <p className={styles::description} data-flx="app.not-found-page.description">
                    {tr!("The page you're looking for doesn't exist or has been moved.")}
                </p>
            </div>
            <div className={styles::actions} data-flx="app.not-found-page.actions">
                <Link to={routes::ME} data-flx="app.not-found-page.link">
                    <Button data-flx="app.not-found-page.button">{tr!("Go to home")}</Button>
                </Link>
            </div>
        </div>
    }
}
