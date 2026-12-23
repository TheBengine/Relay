// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/DesktopSettingsTabs.ts and the lists in
// fluxer_app/src/features/app/components/dialogs/components/AllSettingsRenderer.tsx

//! The pages of the settings window. Each area hands in its own, in its `register()`:
//!
//! ```ignore
//! register_settings_tab("language", |page| jsx! { <LanguageTab/> });
//! register_inline_settings_tab("chat_settings", |page| jsx! { <ChatSettingsInlineContent/> }); // among search results
//! register_settings_tab_addition("account_security", |page| ...);                              // below another's page
//! ```

use super::Tab;
use base::Str;
use std::cell::RefCell;
use std::rc::Rc;
use view::Node;

/// What a page is told.
#[derive(Clone, PartialEq, Default)]
pub struct SettingsTabPage {
    pub tab: Tab,
    /// The part of the page to begin with.
    pub initial_subtab: Option<Str>,
    pub initial_guild_id: Option<base::Id>,
    /// Among search results: what was looked for.
    pub search_query: Option<Str>,
}

type Page = Rc<dyn Fn(SettingsTabPage) -> Node>;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Page,
    Inline,
    Addition,
}

thread_local!(static PAGES: RefCell<Vec<(Kind, Tab, Page)>> = const { RefCell::new(Vec::new()) });

fn register(kind: Kind, tab: Tab, page: impl Fn(SettingsTabPage) -> Node + 'static) {
    PAGES.with_borrow_mut(|pages| {
        pages.retain(|(other_kind, other, _)| (*other_kind, *other) != (kind, tab));
        pages.push((kind, tab, Rc::new(page)));
    });
}
fn find(kind: Kind, tab: &str) -> Option<Page> {
    PAGES.with_borrow(|pages| pages.iter().find(|(is, of, _)| *is == kind && *of == tab).map(|(.., page)| page.clone()))
}

pub fn register_settings_tab(tab: Tab, page: impl Fn(SettingsTabPage) -> Node + 'static) {
    register(Kind::Page, tab, page);
}
/// Only for a tab that looks different among the search results.
pub fn register_inline_settings_tab(tab: Tab, page: impl Fn(SettingsTabPage) -> Node + 'static) {
    register(Kind::Inline, tab, page);
}
pub fn register_settings_tab_addition(tab: Tab, page: impl Fn(SettingsTabPage) -> Node + 'static) {
    register(Kind::Addition, tab, page);
}

/// Nothing while its area has not handed it in.
pub fn get_settings_tab_component(page: SettingsTabPage) -> Option<Node> {
    find(Kind::Page, page.tab).map(|draw| draw(page))
}
pub fn get_inline_settings_tab_component(page: SettingsTabPage) -> Option<Node> {
    find(Kind::Inline, page.tab).or_else(|| find(Kind::Page, page.tab)).map(|draw| draw(page))
}
/// `RELAY_USER_TAB_ADDITIONS`: the end of the page of that tab. The page itself draws it.
pub fn get_settings_tab_addition(page: SettingsTabPage) -> Option<Node> {
    find(Kind::Addition, page.tab).map(|draw| draw(page))
}
