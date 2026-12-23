// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/useAutocompleteGifSearch.ts

use host::log::Logger;
use state::expressions::gif_commands::{self, Gif};
use std::collections::HashMap;
use std::rc::Rc;
use view::prelude::*;

static LOGGER: Logger = Logger::new("useLexicalAutocomplete");
const GIF_SEARCH_DEBOUNCE_MS: i32 = 250;

type Gifs = Rc<Vec<Rc<Gif>>>;

/// The GIFs for `query`, `None` when none is asked for. While it is searched for, those found before stay.
pub fn use_autocomplete_gif_search(query: Option<Str>) -> Gifs {
    let results = use_state(Gifs::default);
    let known = use_ref(HashMap::<Str, Gifs>::new);
    let current = use_ref(|| None::<Str>);
    let wait = use_ref(|| None::<Timer>);
    let is_there = use_ref(|| true);
    use_effect((), move || move || is_there.set(false));
    use_effect(query.clone(), move || {
        wait.set(None);
        let Some(query) = query.filter(|query| !query.is_empty()) else {
            current.set(None);
            if !rx::untracked(|| results.get()).is_empty() {
                results.set(Gifs::default());
            }
            return;
        };
        if current.with(|current| current.as_ref() == Some(&query)) {
            return;
        }
        if let Some(gifs) = known.with(|known| known.get(&query).cloned()) {
            current.set(Some(query));
            results.set(gifs);
            return;
        }
        wait.set(Some(Timer::after(GIF_SEARCH_DEBOUNCE_MS, move || {
            current.set(Some(query.clone()));
            view::spawn(async move {
                let answer = gif_commands::search(&query).await;
                if !is_there.get() {
                    return;
                }
                let gifs = match answer {
                    Ok(gifs) => {
                        let gifs = Rc::new(gifs);
                        known.update(|known| known.insert(query.clone(), gifs.clone()));
                        gifs
                    }
                    Err(error) => {
                        LOGGER.error(format!("GIF search failed: {error}"));
                        Gifs::default()
                    }
                };
                if current.with(|current| current.as_ref() == Some(&query)) {
                    results.set(gifs);
                }
            });
        })));
    });
    results.get()
}
