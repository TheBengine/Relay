// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/LocaleUtils.ts

//! Languages and countries. The window itself speaks English only; the chosen language still decides how dates are written.

use base::wire::{self, Field};
use base::{time, Str};
use host::log::Logger;
use std::cell::RefCell;

const LOGGER: Logger = Logger::new("LocaleUtils");
const DEFAULT_LOCALE: &str = "en-US";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocaleInfo {
    pub code: &'static str,
    pub name: &'static str,
    pub native_name: &'static str,
    pub flag: Option<&'static str>,
    pub flag_image_url: Option<&'static str>,
}

const fn locale(
    code: &'static str,
    name: &'static str,
    native_name: &'static str,
    flag: Option<&'static str>,
    flag_image_url: Option<&'static str>,
) -> LocaleInfo {
    LocaleInfo { code, name, native_name, flag, flag_image_url }
}

pub const SUPPORTED_LOCALES: &[LocaleInfo] = &[
    locale("ar", "Arabic", "العربية", None, Some(css::files::IMAGES_ARAB_LEAGUE_FLAG_SVG)),
    locale("be", "Belarusian", "Беларуская", None, None),
    locale("bg", "Bulgarian", "Български", Some("🇧🇬"), None),
    locale("bn", "Bangla", "বাংলা", Some("🇧🇩"), None),
    locale("ca", "Catalan", "Català", None, None),
    locale("cs", "Czech", "Čeština", Some("🇨🇿"), None),
    locale("da", "Danish", "Dansk", Some("🇩🇰"), None),
    locale("de", "German", "Deutsch", Some("🇩🇪"), None),
    locale("el", "Greek", "Ελληνικά", Some("🇬🇷"), None),
    locale("en-GB", "English", "English", Some("🇬🇧"), None),
    locale("en-US", "English (US)", "English (US)", Some("🇺🇸"), None),
    locale("es-ES", "Spanish (Spain)", "Español (España)", Some("🇪🇸"), None),
    locale("es-419", "Spanish (Latin America)", "Español (Latinoamérica)", None, None),
    locale("fi", "Finnish", "Suomi", Some("🇫🇮"), None),
    locale("fil", "Filipino", "Filipino", Some("🇵🇭"), None),
    locale("fr", "French", "Français", Some("🇫🇷"), None),
    locale("he", "Hebrew", "עברית", Some("🇮🇱"), None),
    locale("hi", "Hindi", "हिन्दी", Some("🇮🇳"), None),
    locale("hr", "Croatian", "Hrvatski", Some("🇭🇷"), None),
    locale("hu", "Hungarian", "Magyar", Some("🇭🇺"), None),
    locale("id", "Indonesian", "Bahasa Indonesia", Some("🇮🇩"), None),
    locale("it", "Italian", "Italiano", Some("🇮🇹"), None),
    locale("ja", "Japanese", "日本語", Some("🇯🇵"), None),
    locale("ko", "Korean", "한국어", Some("🇰🇷"), None),
    locale("lt", "Lithuanian", "Lietuvių", Some("🇱🇹"), None),
    locale("lv", "Latvian", "Latviešu", Some("🇱🇻"), None),
    locale("nl", "Dutch", "Nederlands", Some("🇳🇱"), None),
    locale("no", "Norwegian", "Norsk", Some("🇳🇴"), None),
    locale("pl", "Polish", "Polski", Some("🇵🇱"), None),
    locale("pt-BR", "Portuguese (Brazil)", "Português (Brasil)", Some("🇧🇷"), None),
    locale("pt-PT", "Portuguese (Portugal)", "Português (Portugal)", Some("🇵🇹"), None),
    locale("ro", "Romanian", "Română", Some("🇷🇴"), None),
    locale("ru", "Russian", "Русский", Some("🇷🇺"), None),
    locale("sk", "Slovak", "Slovenčina", Some("🇸🇰"), None),
    locale("sl", "Slovenian", "Slovenščina", Some("🇸🇮"), None),
    locale("sq", "Albanian", "Shqip", Some("🇦🇱"), None),
    locale("sv-SE", "Swedish", "Svenska", Some("🇸🇪"), None),
    locale("th", "Thai", "ไทย", Some("🇹🇭"), None),
    locale("tok", "Toki Pona", "toki pona", None, None),
    locale("tr", "Turkish", "Türkçe", Some("🇹🇷"), None),
    locale("uk", "Ukrainian", "Українська", Some("🇺🇦"), None),
    locale("vi", "Vietnamese", "Tiếng Việt", Some("🇻🇳"), None),
    locale("zh-CN", "Chinese (simplified)", "中文 (简体)", Some("🇨🇳"), None),
    locale("zh-TW", "Chinese (traditional)", "中文 (繁體)", Some("🇹🇼"), None),
];

/// `DiscoverySupportedLanguages`
const DISCOVERY_LANGUAGES: &[&str] = &[
    "ar", "bg", "cs", "da", "de", "el", "en-US", "es-ES", "es-419", "fi", "fr", "he",
    "hi", "hr", "hu", "id", "it", "ja", "ko", "lt", "nl", "no", "pl", "pt-BR",
    "ro", "ru", "sv-SE", "th", "tr", "uk", "vi", "zh-CN", "zh-TW",
];

thread_local! {
    static LOCAL_LOCALE_OVERRIDE: RefCell<Option<Str>> = const { RefCell::new(None) };
}

fn supported(code: &str) -> Option<&'static LocaleInfo> {
    SUPPORTED_LOCALES.iter().find(|locale| locale.code == code)
}

pub fn get_current_locale() -> Str {
    let locale = crate::user_settings().locale();
    if locale.is_empty() {
        Str::Static(DEFAULT_LOCALE)
    } else {
        locale
    }
}

/// In whose way dates and numbers are written.
pub fn get_formatting_locale() -> Str {
    thread_local! {
        static SYSTEM: Str = time::system_locale().into();
    }
    let regional_format = crate::user_settings().regional_format();
    let language = get_current_locale();
    SYSTEM.with(|system| time::regional_locale(regional_format.as_deref(), &language, system).to_string().into())
}

pub fn get_current_or_detected_locale() -> Str {
    LOCAL_LOCALE_OVERRIDE.with_borrow(Clone::clone).unwrap_or_else(get_current_locale)
}

/// Keeps the language with the account.
pub fn set_locale(locale_code: &str) {
    let Some(locale) = supported(locale_code) else {
        LOGGER.warn(format!("Unsupported locale: {locale_code}"));
        return;
    };
    if get_current_locale() == locale.code {
        return;
    }
    view::spawn(async move {
        let settings = wire::UserSettings { locale: Field::Is(Str::Static(locale.code)), ..Default::default() };
        if crate::user_settings().save_settings(settings).await.is_err() {
            LOGGER.error(format!("Failed to persist locale {}", locale.code));
        }
    });
}

/// Only for this window, before anybody has signed in.
pub fn set_local_locale(locale_code: &str) {
    let Some(locale) = supported(locale_code) else {
        LOGGER.warn(format!("Unsupported locale: {locale_code}"));
        return;
    };
    LOCAL_LOCALE_OVERRIDE.set(Some(Str::Static(locale.code)));
    crate::user_settings().apply_local_locale(locale.code);
}

pub fn get_discovery_language_label(code: &str) -> Str {
    if code == "en-US" {
        return Str::Static("English");
    }
    supported(code).map_or_else(|| code.to_string().into(), |locale| Str::Static(locale.name))
}

/// Code and name, by name.
pub fn get_sorted_discovery_languages() -> Vec<(&'static str, Str)> {
    let mut languages: Vec<_> = DISCOVERY_LANGUAGES.iter().map(|code| (*code, get_discovery_language_label(code))).collect();
    languages.sort_by(|a, b| {
        let by_name = time::compare(&a.1, &b.1, DEFAULT_LOCALE, r#"{"sensitivity":"base"}"#);
        by_name.then_with(|| time::compare(a.0, b.0, DEFAULT_LOCALE, "{}"))
    });
    languages
}

pub fn get_sorted_locales() -> Vec<LocaleInfo> {
    let mut locales = SUPPORTED_LOCALES.to_vec();
    locales.sort_by(|a, b| time::compare(a.code, b.code, DEFAULT_LOCALE, "{}"));
    locales
}
