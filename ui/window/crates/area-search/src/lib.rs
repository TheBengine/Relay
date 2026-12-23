// SPDX-License-Identifier: AGPL-3.0-or-later

//! P9: message search, its results, and the quick switcher.

mod bar;
mod quick;
mod results;
mod rules;

use quick::quick_switcher::quick_switcher;
use rules::channel_search::channel_search;
use state::slots;
use view::jsx;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    slots::WEB_SEARCH_MENU_ITEMS.fill(|slots::MenuFor { about, on_close }| jsx! { <shared::search_providers::WebSearchMenuItems selection_text={about} on_close={on_close} /> });
    slots::TRANSLATE_MENU_ITEMS.fill(|slots::MenuFor { about, on_close }| {
        jsx! { <shared::search_providers::TranslateSelectionMenuItems selection_text={about} on_close={on_close} /> }
    });
    rules::search_history::start();
    rules::channel_search::start();
    quick::quick_switcher::start();
    slots::OPEN_QUICK_SWITCHER.fill(|()| quick_switcher().show());
    slots::QUICK_SWITCHER_IS_OPEN.fill(|()| quick_switcher().is_open.get_untracked());
    slots::TOGGLE_QUICK_SWITCHER.fill(|()| quick_switcher().toggle());
    slots::MESSAGE_SEARCH_BAR.fill(|slots::MessageSearchBar { channel, high_contrast, focus }| {
        use bar::message_search_bar::MessageSearchBar;
        jsx! { <MessageSearchBar channel={channel} high_contrast={high_contrast} focus={focus} /> }
    });
    slots::CHANNEL_SEARCH_RESULTS.fill(|channel| {
        use results::channel_search_results::ChannelSearchResults;
        jsx! { <ChannelSearchResults channel={channel} /> }
    });
    slots::CHANNEL_SEARCH.fill(|channel| {
        let Some(channel) = channel else { return Default::default() };
        let context = channel_search().of(&channel);
        slots::ChannelSearch { query: context.query.get().text().into(), is_active: context.is_active.get() }
    });
    slots::HIDE_CHANNEL_SEARCH.fill(|channel| channel_search().of(&channel).is_active.set(false));
}
