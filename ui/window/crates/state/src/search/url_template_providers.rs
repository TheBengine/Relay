// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/{UrlTemplateProviderStore,SearchEngine,ReverseImageSearch}.ts,
// fluxer_app/src/features/messaging/state/Translation.ts and
// fluxer_app/src/features/search/utils/SearchProviderUtils.ts

//! Pages elsewhere that selected text or a picture can be looked up on: search engines, translators, picture searches.

use crate::user_settings;
use base::Str;
use host::synced::preferences::SearchEngineSettings;
use host::synced::field;
use rx::Obs;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UrlTemplateProvider {
    pub id: Str,
    pub name: Str,
    pub url_template: Str,
    pub is_built_in: bool,
    pub enabled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProviderKind {
    Text,
    Image,
    Translate,
}

impl ProviderKind {
    /// What stands in the address in place of the text or the picture's address.
    pub fn placeholder(self) -> &'static str {
        if self == Self::Image { "{url}" } else { "{query}" }
    }
    fn default_id(self, settings: &mut SearchEngineSettings) -> &mut Option<Str> {
        match self {
            Self::Text => &mut settings.text_search_engine_id,
            Self::Image => &mut settings.reverse_image_search_engine_id,
            Self::Translate => &mut settings.translation_provider_id,
        }
    }
}

const SEARCH_ENGINES: [[&str; 3]; 12] = [
    ["google", "Google", "https://www.google.com/search?q={query}"],
    ["bing", "Bing", "https://www.bing.com/search?q={query}"],
    ["duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q={query}"],
    ["yahoo", "Yahoo", "https://search.yahoo.com/search?p={query}"],
    ["ecosia", "Ecosia", "https://www.ecosia.org/search?q={query}"],
    ["brave", "Brave Search", "https://search.brave.com/search?q={query}"],
    ["startpage", "Startpage", "https://www.startpage.com/do/dsearch?query={query}"],
    ["yandex", "Yandex", "https://yandex.com/search/?text={query}"],
    ["wikipedia", "Wikipedia", "https://en.wikipedia.org/w/index.php?search={query}"],
    ["youtube", "YouTube", "https://www.youtube.com/results?search_query={query}"],
    ["github", "GitHub", "https://github.com/search?q={query}"],
    ["reddit", "Reddit", "https://www.reddit.com/search/?q={query}"],
];
const IMAGE_SEARCHES: [[&str; 3]; 6] = [
    ["google_lens", "Google Lens", "https://lens.google.com/uploadbyurl?url={url}"],
    ["yandex", "Yandex", "https://yandex.com/images/search?rpt=imageview&url={url}"],
    ["bing", "Bing", "https://www.bing.com/images/searchbyimage?cbir=sbi&imgurl={url}"],
    ["tineye", "TinEye", "https://tineye.com/search?url={url}"],
    ["saucenao", "SauceNAO", "https://saucenao.com/search.php?url={url}"],
    ["iqdb", "IQDB", "https://iqdb.org/?url={url}"],
];
const TRANSLATORS: [[&str; 3]; 7] = [
    ["google_translate", "Google Translate", "https://translate.google.com/?sl=auto&tl=auto&text={query}&op=translate"],
    ["deepl", "DeepL", "https://www.deepl.com/translator#auto/auto/{query}"],
    ["bing_translator", "Bing Translator", "https://www.bing.com/translator/?text={query}"],
    ["yandex_translate", "Yandex Translate", "https://translate.yandex.com/?text={query}"],
    ["reverso", "Reverso", "https://www.reverso.net/text-translation#sl=auto&tl=eng&text={query}"],
    ["linguee", "Linguee", "https://www.linguee.com/english-german/search?source=auto&query={query}"],
    ["papago", "Papago", "https://papago.naver.com/?st={query}"],
];

pub struct UrlTemplateProviderStore {
    kind: ProviderKind,
    engines: Obs<Vec<UrlTemplateProvider>>,
}

impl UrlTemplateProviderStore {
    /// Only the first of `built_in` is switched on.
    fn new(kind: ProviderKind, built_in: &[[&'static str; 3]]) -> Self {
        let provider = |(index, [id, name, url]): (usize, &[&'static str; 3])| UrlTemplateProvider {
            id: (*id).into(),
            name: (*name).into(),
            url_template: (*url).into(),
            is_built_in: true,
            enabled: index == 0,
        };
        Self { kind, engines: Obs::new(built_in.iter().enumerate().map(provider).collect()) }
    }

    pub fn engines(&self) -> Vec<UrlTemplateProvider> {
        self.engines.get()
    }
    pub fn enabled_engines(&self) -> Vec<UrlTemplateProvider> {
        self.engines.with(|engines| engines.iter().filter(|engine| engine.enabled).cloned().collect())
    }
    fn default_engine_id(&self) -> Option<Str> {
        let mut settings = user_settings().get_sub_preference(field::SEARCH_ENGINES)?.as_ref().clone();
        self.kind.default_id(&mut settings).take().filter(|id| !id.is_empty())
    }
    pub fn default_engine(&self) -> Option<UrlTemplateProvider> {
        let id = self.default_engine_id()?;
        self.enabled_engines().into_iter().find(|engine| engine.id == id)
    }
    /// The chosen one, or the only one.
    pub fn effective_default_engine(&self) -> Option<UrlTemplateProvider> {
        self.default_engine().or_else(|| match &self.enabled_engines()[..] {
            [only] => Some(only.clone()),
            _ => None,
        })
    }
    pub fn non_default_enabled_engines(&self) -> Vec<UrlTemplateProvider> {
        let default = self.default_engine().map(|engine| engine.id);
        self.enabled_engines().into_iter().filter(|engine| Some(&engine.id) != default.as_ref()).collect()
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut UrlTemplateProvider)) -> bool {
        let mut engines = self.engines.get_untracked();
        let Some(engine) = engines.iter_mut().find(|engine| &*engine.id == id) else { return false };
        change(engine);
        self.engines.set(engines);
        true
    }
    pub fn set_enabled(&self, id: &str, enabled: bool) {
        if self.change(id, |engine| engine.enabled = enabled) && !enabled {
            self.forget_default(id);
        }
    }
    pub fn set_default_engine(&self, id: &str) {
        if self.change(id, |engine| engine.enabled = true) {
            self.keep_default(Some(id.to_owned().into()));
        }
    }
    pub fn add_custom_engine(&self, name: Str, url_template: Str) {
        let mut engines = self.engines.get_untracked();
        let id = format!("custom_{}_{:06x}", base::time::now(), (js_sys::Math::random() * f64::from(1 << 24)) as u32);
        engines.push(UrlTemplateProvider { id: id.into(), name, url_template, is_built_in: false, enabled: true });
        self.engines.set(engines);
    }
    pub fn remove_custom_engine(&self, id: &str) {
        let mut engines = self.engines.get_untracked();
        engines.retain(|engine| engine.is_built_in || &*engine.id != id);
        self.engines.set(engines);
        self.forget_default(id);
    }
    pub fn update_custom_engine(&self, id: &str, name: Str, url_template: Str) {
        self.change(id, |engine| {
            if !engine.is_built_in {
                (engine.name, engine.url_template) = (name, url_template);
            }
        });
    }

    pub fn build_search_url(&self, id: &str, query: &str) -> Option<String> {
        let query: String = js_sys::encode_uri_component(query).into();
        self.engines().into_iter().find(|engine| &*engine.id == id).map(|engine| engine.url_template.replace(self.kind.placeholder(), &query))
    }

    fn forget_default(&self, id: &str) {
        if rx::untracked(|| self.default_engine_id()).as_deref() == Some(id) {
            self.keep_default(None);
        }
    }
    fn keep_default(&self, id: Option<Str>) {
        let current = rx::untracked(|| user_settings().get_sub_preference(field::SEARCH_ENGINES));
        let mut next = current.map(|current| current.as_ref().clone()).unwrap_or_default();
        *self.kind.default_id(&mut next) = id;
        user_settings().set_sub_preference(field::SEARCH_ENGINES, Rc::new(next));
    }
}

rx::store!(pub fn search_engine() -> UrlTemplateProviderStore = UrlTemplateProviderStore::new(ProviderKind::Text, &SEARCH_ENGINES););
rx::store!(pub fn reverse_image_search() -> UrlTemplateProviderStore = UrlTemplateProviderStore::new(ProviderKind::Image, &IMAGE_SEARCHES););
rx::store!(pub fn translation() -> UrlTemplateProviderStore = UrlTemplateProviderStore::new(ProviderKind::Translate, &TRANSLATORS););

pub fn get_search_provider_store(kind: ProviderKind) -> &'static UrlTemplateProviderStore {
    match kind {
        ProviderKind::Text => search_engine(),
        ProviderKind::Image => reverse_image_search(),
        ProviderKind::Translate => translation(),
    }
}

pub fn start() {
    let keep = |name, store: &'static UrlTemplateProviderStore, version| {
        host::storage::persist(name).field("engines", &store.engines).version(version).start();
    };
    keep("SearchEngine", search_engine(), 2);
    keep("ReverseImageSearch", reverse_image_search(), 2);
    keep("Translation", translation(), 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_follows_what_is_switched_on() {
        let store = translation();
        assert_eq!(store.effective_default_engine().unwrap().id, "google_translate");
        assert_eq!(store.default_engine(), None);
        store.set_default_engine("deepl");
        assert_eq!(store.default_engine().unwrap().id, "deepl");
        let others: Vec<_> = store.non_default_enabled_engines().into_iter().map(|engine| engine.id).collect();
        assert_eq!(others, ["google_translate"]);
        store.set_enabled("deepl", false);
        assert_eq!((store.default_engine(), store.enabled_engines().len()), (None, 1));
        store.remove_custom_engine("papago");
        assert_eq!(store.engines().len(), TRANSLATORS.len(), "a built-in one stays");
    }

    #[test]
    fn it_reads_what_the_present_window_wrote() {
        let text = r#"{"id":"a","name":"A","urlTemplate":"https://a/{query}","isBuiltIn":false,"enabled":true}"#;
        let read: UrlTemplateProvider = serde_json::from_str(text).unwrap();
        assert_eq!((&*read.url_template, read.is_built_in), ("https://a/{query}", false));
        assert_eq!(serde_json::to_string(&read).unwrap(), text);
    }
}
