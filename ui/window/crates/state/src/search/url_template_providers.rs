// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/UrlTemplateProviderStore.ts, SearchEngine.ts, ReverseImageSearch.ts,
// features/messaging/state/Translation.ts and search/utils/SearchProviderUtils.ts

//! Pages on the web that a text or a picture is searched or translated with.

use crate::user_settings;
use base::{text::encode_uri_component, Str};
use host::storage::persist;
use host::synced::field;
use host::synced::preferences::SearchEngineSettings;
use rx::Obs;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SearchProviderMode {
    Text,
    Image,
    Translate,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlTemplateProvider {
    pub id: Str,
    pub name: Str,
    pub url_template: Str,
    pub enabled: bool,
    pub is_built_in: bool,
}

pub struct UrlTemplateProviders {
    mode: SearchProviderMode,
    pub engines: Obs<Vec<UrlTemplateProvider>>,
}

type BuiltIn = (&'static str, &'static str, &'static str);

/// The first one is offered until another is chosen.
const SEARCH_ENGINES: &[BuiltIn] = &[
    ("google", "Google", "https://www.google.com/search?q={query}"),
    ("bing", "Bing", "https://www.bing.com/search?q={query}"),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q={query}"),
    ("yahoo", "Yahoo", "https://search.yahoo.com/search?p={query}"),
    ("ecosia", "Ecosia", "https://www.ecosia.org/search?q={query}"),
    ("brave", "Brave Search", "https://search.brave.com/search?q={query}"),
    ("startpage", "Startpage", "https://www.startpage.com/do/dsearch?query={query}"),
    ("yandex", "Yandex", "https://yandex.com/search/?text={query}"),
    ("wikipedia", "Wikipedia", "https://en.wikipedia.org/w/index.php?search={query}"),
    ("youtube", "YouTube", "https://www.youtube.com/results?search_query={query}"),
    ("github", "GitHub", "https://github.com/search?q={query}"),
    ("reddit", "Reddit", "https://www.reddit.com/search/?q={query}"),
];
const REVERSE_IMAGE_SEARCHES: &[BuiltIn] = &[
    ("google_lens", "Google Lens", "https://lens.google.com/uploadbyurl?url={url}"),
    ("yandex", "Yandex", "https://yandex.com/images/search?rpt=imageview&url={url}"),
    ("bing", "Bing", "https://www.bing.com/images/searchbyimage?cbir=sbi&imgurl={url}"),
    ("tineye", "TinEye", "https://tineye.com/search?url={url}"),
    ("saucenao", "SauceNAO", "https://saucenao.com/search.php?url={url}"),
    ("iqdb", "IQDB", "https://iqdb.org/?url={url}"),
];
const TRANSLATORS: &[BuiltIn] = &[
    ("google_translate", "Google Translate", "https://translate.google.com/?sl=auto&tl=auto&text={query}&op=translate"),
    ("deepl", "DeepL", "https://www.deepl.com/translator#auto/auto/{query}"),
    ("bing_translator", "Bing Translator", "https://www.bing.com/translator/?text={query}"),
    ("yandex_translate", "Yandex Translate", "https://translate.yandex.com/?text={query}"),
    ("reverso", "Reverso", "https://www.reverso.net/text-translation#sl=auto&tl=eng&text={query}"),
    ("linguee", "Linguee", "https://www.linguee.com/english-german/search?source=auto&query={query}"),
    ("papago", "Papago", "https://papago.naver.com/?st={query}"),
];

impl SearchProviderMode {
    /// What stands for the text or the picture in an address.
    pub fn placeholder(self) -> &'static str {
        if self == Self::Image { "{url}" } else { "{query}" }
    }
}

rx::store!(fn search_engine() -> UrlTemplateProviders = UrlTemplateProviders::new(SearchProviderMode::Text, SEARCH_ENGINES););
rx::store!(fn reverse_image_search() -> UrlTemplateProviders = UrlTemplateProviders::new(SearchProviderMode::Image, REVERSE_IMAGE_SEARCHES););
rx::store!(fn translation() -> UrlTemplateProviders = UrlTemplateProviders::new(SearchProviderMode::Translate, TRANSLATORS););

/// `getSearchProviderStore`
pub fn search_providers(mode: SearchProviderMode) -> &'static UrlTemplateProviders {
    match mode {
        SearchProviderMode::Text => search_engine(),
        SearchProviderMode::Image => reverse_image_search(),
        SearchProviderMode::Translate => translation(),
    }
}

pub fn start() {
    persist("SearchEngine").version(2).field("engines", &search_engine().engines).start();
    persist("ReverseImageSearch").version(2).field("engines", &reverse_image_search().engines).start();
    persist("Translation").version(1).field("engines", &translation().engines).start();
}

impl UrlTemplateProviders {
    fn new(mode: SearchProviderMode, built_ins: &[BuiltIn]) -> Self {
        let provider = |(place, (id, name, url)): (usize, &BuiltIn)| UrlTemplateProvider {
            id: (*id).into(),
            name: (*name).into(),
            url_template: (*url).into(),
            enabled: place == 0,
            is_built_in: true,
        };
        Self { mode, engines: Obs::new(built_ins.iter().enumerate().map(provider).collect()) }
    }

    fn find(&self, id: &str) -> Option<UrlTemplateProvider> {
        self.engines.with(|engines| engines.iter().find(|engine| &*engine.id == id).cloned())
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut UrlTemplateProvider)) {
        self.engines.update(|engines| {
            if let Some(engine) = engines.iter_mut().find(|engine| &*engine.id == id) {
                change(engine);
            }
        });
    }

    pub fn enabled_engines(&self) -> Vec<UrlTemplateProvider> {
        self.engines.with(|engines| engines.iter().filter(|engine| engine.enabled).cloned().collect())
    }

    fn default_engine_id(&self) -> Option<Str> {
        let settings = user_settings().get_sub_preference(field::SEARCH_ENGINES)?;
        let id = match self.mode {
            SearchProviderMode::Text => settings.text_search_engine_id.clone(),
            SearchProviderMode::Image => settings.reverse_image_search_engine_id.clone(),
            SearchProviderMode::Translate => settings.translation_provider_id.clone(),
        };
        id.filter(|id| !id.is_empty())
    }

    /// The one this user chose.
    pub fn default_engine(&self) -> Option<UrlTemplateProvider> {
        self.find(&self.default_engine_id()?).filter(|engine| engine.enabled)
    }

    /// The chosen one, or the only one.
    pub fn effective_default_engine(&self) -> Option<UrlTemplateProvider> {
        self.default_engine().or_else(|| {
            let mut enabled = self.enabled_engines();
            enabled.pop().filter(|_| enabled.is_empty())
        })
    }

    pub fn non_default_enabled_engines(&self) -> Vec<UrlTemplateProvider> {
        let default = self.default_engine().map(|engine| engine.id);
        let mut engines = self.enabled_engines();
        engines.retain(|engine| Some(&engine.id) != default.as_ref());
        engines
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) {
        self.change(id, |engine| engine.enabled = enabled);
        if !enabled {
            self.forget_default(id);
        }
    }

    pub fn set_default_engine(&self, id: &str) {
        if rx::untracked(|| self.find(id)).is_some() {
            self.change(id, |engine| engine.enabled = true);
            self.persist_default(Some(id.to_owned().into()));
        }
    }

    pub fn add_custom_engine(&self, name: Str, url_template: Str) {
        let random = (js_sys::Math::random() * 1e9) as u64;
        let id = format!("custom_{}_{random:x}", js_sys::Date::now()).into();
        self.engines.update(|engines| engines.push(UrlTemplateProvider { id, name, url_template, enabled: true, is_built_in: false }));
    }

    pub fn remove_custom_engine(&self, id: &str) {
        self.engines.update(|engines| engines.retain(|engine| engine.is_built_in || &*engine.id != id));
        if rx::untracked(|| self.find(id)).is_none() {
            self.forget_default(id);
        }
    }

    pub fn update_custom_engine(&self, id: &str, name: Str, url_template: Str) {
        self.change(id, |engine| {
            if !engine.is_built_in {
                engine.name = name;
                engine.url_template = url_template;
            }
        });
    }

    pub fn build_search_url(&self, id: &str, query: &str) -> Option<String> {
        let engine = rx::untracked(|| self.find(id))?;
        Some(engine.url_template.replace(self.mode.placeholder(), &encode_uri_component(query)))
    }

    fn forget_default(&self, id: &str) {
        if rx::untracked(|| self.default_engine_id()).is_some_and(|known| &*known == id) {
            self.persist_default(None);
        }
    }

    fn persist_default(&self, id: Option<Str>) {
        let current = rx::untracked(|| user_settings().get_sub_preference(field::SEARCH_ENGINES));
        let mut next = current.map(|settings| SearchEngineSettings::clone(&settings)).unwrap_or_default();
        *match self.mode {
            SearchProviderMode::Text => &mut next.text_search_engine_id,
            SearchProviderMode::Image => &mut next.reverse_image_search_engine_id,
            SearchProviderMode::Translate => &mut next.translation_provider_id,
        } = id;
        user_settings().set_sub_preference(field::SEARCH_ENGINES, Rc::new(next));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_address_and_knows_the_only_one() {
        let engines = search_providers(SearchProviderMode::Text);
        let url = engines.build_search_url("duckduckgo", "a b&c$1");
        assert_eq!(url.as_deref(), Some("https://duckduckgo.com/?q=a%20b%26c%241"));
        assert_eq!(engines.effective_default_engine().map(|engine| engine.id), Some("google".into()));
        engines.set_enabled("bing", true);
        assert_eq!(engines.effective_default_engine(), None);
        engines.set_enabled("bing", false);
    }

    #[test]
    fn is_kept_as_the_present_window_keeps_it() {
        let engine = search_providers(SearchProviderMode::Image).find("iqdb");
        let json = serde_json::to_string(&engine).unwrap_or_default();
        assert_eq!(json, r#"{"id":"iqdb","name":"IQDB","urlTemplate":"https://iqdb.org/?url={url}","enabled":false,"isBuiltIn":true}"#);
    }
}
