// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/hooks/useThemeExists.ts and buildThemeCssUrl of features/theme/utils/ThemeUtils.ts

use std::cell::Cell;
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ThemeExistsStatus {
    #[default]
    Loading,
    Ready,
    Error,
}

/// Where the CSS of a shared theme stands on the instance's media server.
pub fn theme_css_url(media_endpoint: &str, theme_id: &str) -> Option<String> {
    let base = media_endpoint.strip_suffix('/').unwrap_or(media_endpoint);
    (!media_endpoint.is_empty()).then(|| format!("{base}/themes/{theme_id}.css"))
}

async fn is_there(url: Option<String>) -> bool {
    let Some(url) = url else { return false };
    let options = web::RequestInit::new();
    options.set_method("HEAD");
    let response = JsFuture::from(dom::window().fetch_with_str_and_init(&url, &options)).await;
    response.ok().and_then(|response| response.dyn_into::<web::Response>().ok()).is_some_and(|response| response.ok())
}

/// Asks the media server whether a shared theme is still there.
pub fn use_theme_exists(theme_id: &str, media_endpoint: &str) -> ThemeExistsStatus {
    let status = use_state(ThemeExistsStatus::default);
    let url = theme_css_url(media_endpoint, theme_id);
    use_effect(url.clone(), {
        let status = status.clone();
        move || {
            let cancelled = Rc::new(Cell::new(false));
            status.set(ThemeExistsStatus::Loading);
            view::spawn(with!((cancelled) async move {
                let there = is_there(url).await;
                if !cancelled.get() {
                    status.set(if there { ThemeExistsStatus::Ready } else { ThemeExistsStatus::Error });
                }
            }));
            move || cancelled.set(true)
        }
    });
    status.get()
}
