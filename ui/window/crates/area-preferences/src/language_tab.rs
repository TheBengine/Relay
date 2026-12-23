// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/LanguageTab.tsx

//! The source's choice of a spelling engine and its dictionaries only show in Electron.

use crate::{said, set_user};
use base::constants::user_constants::{time_format_types, timestamp_format_types};
use base::time;
use base::tr;
use css::LanguageTab as styles;
use icons::TranslateIcon;
use state::expressions::emoji_utils::get_emoji_url;
use state::messaging::spellcheck::spellcheck;
use state::user::date_formatting::{resolve_hour12, to_date_format_preset};
use state::user::locale_utils::{get_current_locale, get_formatting_locale, get_sorted_locales, set_locale, LocaleInfo};
use state::user::user_message_descriptors::interface_language_descriptor;
use state::user_settings;
use ui::combobox::{Combobox, ComboboxDensity, ComboboxOption, MaxMenuHeight};
use ui::components::form::Switch;
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer, SettingsTabContent};
use ui::radio_group::{RadioGroup, RadioOption};
use ui::Tooltip;
use view::prelude::*;

const REGIONAL_FORMATS: &str = "ar-AE ar-EG ar-SA be-BY bg-BG bn-BD bn-IN ca-ES cs-CZ da-DK de-AT de-CH de-DE el-GR en-AU en-CA en-GB en-IE en-IN en-NZ en-PH en-SG en-US en-ZA es-419 es-AR es-CL es-CO es-ES es-MX es-US et-EE fi-FI fil-PH fr-BE fr-CA fr-CH fr-FR he-IL hi-IN hr-HR hu-HU id-ID is-IS it-CH it-IT ja-JP ko-KR lt-LT lv-LV ms-MY nb-NO nl-BE nl-NL pl-PL pt-BR pt-PT ro-RO ru-RU sk-SK sl-SI sq-AL sr-RS sv-FI sv-SE th-TH tr-TR uk-UA vi-VN zh-CN zh-HK zh-TW";

/// 24 November 2026, 14:30 on this computer's clock.
fn sample_date() -> f64 {
    js_sys::Date::new_with_year_month_day_hr_min_sec(2026, 10, 24, 14, 30, 0).get_time()
}

/// Without accents and capitals.
fn search_text(text: &str) -> String {
    let apart = String::from(js_sys::JsString::from(text).normalize("NFD"));
    apart.chars().filter(|letter| !('\u{300}'..='\u{36f}').contains(letter)).collect::<String>().to_lowercase()
}

/// A name with something smaller at the end of the line.
fn line(name: impl Into<Str>, details: Node, selected: bool, compact: bool, flx: [&'static str; 3]) -> Node {
    let class = cx![
        styles::languageOption,
        (selected, styles::languageOptionSelected),
        if compact { styles::languageOptionCompact } else { styles::languageOptionMenu },
    ];
    jsx! {
        <div className={class} data-flx={flx[0]}>
            <span className={styles::languageName} data-flx={flx[1]}>{name.into()}</span>
            <div className={styles::languageDetails} data-flx={flx[2]}>{details}</div>
        </div>
    }
}

fn language_mark(locale: &LocaleInfo) -> Node {
    let label = tr!("{languageName} flag", languageName = locale.name);
    let picture = |url: Str, class: Str| jsx! {
        <img src={url} alt={label.clone()} aria-hidden="true" className={class} draggable={false}
            data-flx="user.language-selector.render-language-content.flag-image" />
    };
    if let Some(url) = locale.flag_image_url {
        return picture(url.into(), cx![styles::flagImage, styles::flagImageAsset]);
    }
    let Some(flag) = locale.flag else {
        return jsx! {
            <TranslateIcon aria-hidden="true" className={styles::languageMark}
                data-flx="user.language-selector.render-language-content.language-mark" />
        };
    };
    match get_emoji_url(flag) {
        Some(url) => picture(url, styles::flagImage.into()),
        None => jsx! {
            <span className={styles::flagImageText} role="img" aria-label={label}
                data-flx="user.language-selector.render-language-content.flag-image-text">{flag}</span>
        },
    }
}

fn language_line(locale: &LocaleInfo, selected: bool, compact: bool) -> Node {
    let mark = language_mark(locale);
    let mark = if locale.code == "en-GB" {
        let joke = || jsx! {
            <span className={styles::tooltipContent} data-flx="user.language-selector.render-language-content.tooltip-content">
                <span className={styles::tooltipText} data-flx="user.language-selector.render-language-content.tooltip-text">
                    {said("For British eyes only…")}
                </span>
            </span>
        };
        jsx! { <Tooltip text={joke}>{mark}</Tooltip> }
    } else {
        mark
    };
    let details = jsx! {
        <>
            <span className={styles::languageCode} data-flx="user.language-selector.render-language-content.language-code">{locale.name}</span>
            {mark}
        </>
    };
    let flx = [
        "user.language-selector.render-language-content.language-option",
        "user.language-selector.render-language-content.language-name",
        "user.language-selector.render-language-content.language-details",
    ];
    line(locale.native_name, details, selected, compact, flx)
}

#[component]
fn LanguageSelector() -> Node {
    let locales = use_memo((), get_sorted_locales);
    let options = locales.iter().map(|locale| ComboboxOption::new(locale.code, format!("{} {}", locale.native_name, locale.name)));
    let options = options.collect::<Vec<_>>();
    let find = move |option: &ComboboxOption| locales.iter().find(|locale| option.value.as_deref() == Some(locale.code)).copied();
    let render_option = with!((find) move |(option, selected): (ComboboxOption, bool)| {
        find(&option).map(|locale| language_line(&locale, selected, false)).into_node()
    });
    let render_value = with!((find) move |option: ComboboxOption| find(&option).map(|locale| language_line(&locale, false, true)).into_node());
    let filter = |(option, input): (ComboboxOption, Str)| {
        let searched = format!("{} {}", option.label, option.value.unwrap_or_default());
        search_text(&searched).contains(&search_text(input.trim()))
    };
    jsx! {
        <Combobox options={options} value={get_current_locale()} renderOption={render_option} renderValue={render_value} filterOption={filter}
            onChange={|locale: Option<Str>| {
                if let Some(locale) = locale {
                    set_locale(&locale);
                }
            }}
            placeholder={tr!("Search languages…")} isSearchable openMenuOnFocus density={ComboboxDensity::Compact} maxMenuHeight={MaxMenuHeight::Any}
            className={styles::languageSelect} aria-label={tr!("Select interface language")} data-flx="user.language-selector.locale-change" />
    }
}

#[component]
fn RegionalFormatSelector() -> Node {
    let regional = user_settings().regional_format();
    let language: Str = get_current_locale();
    // An option, and the locale it writes with.
    let options = use_memo((regional.clone(), language.clone()), with!((regional, language) move || {
        let mut regions: Vec<(ComboboxOption, Str)> = REGIONAL_FORMATS
            .split(' ')
            .chain(regional.as_deref().filter(|own| *own != "system" && !REGIONAL_FORMATS.split(' ').any(|known| known == *own)))
            .map(|code| (ComboboxOption::new(Str::from(code.to_owned()), time::language_name(code, &language)), code.to_owned().into()))
            .collect();
        regions.sort_by(|(a, _), (b, _)| time::compare(&a.label, &b.label, &language, r#"{"sensitivity":"base"}"#));
        let first = [
            (ComboboxOption::new("language", tr!("Same as language")), language.clone()),
            (ComboboxOption::new("system", tr!("System format")), time::system_locale().into()),
        ];
        first.into_iter().chain(regions).collect::<Vec<_>>()
    }));
    let shown = with!((options) move |option: &ComboboxOption, selected: bool, compact: bool| {
        let Some((_, locale)) = options.iter().find(|(known, _)| known.value == option.value) else { return Node::Empty };
        let date = time::date_time(sample_date(), locale, time::uses_12_hours(locale));
        let sample = format!("{date} · {}", time::local_number(1234.56, locale, r#"{"minimumFractionDigits":2}"#));
        let details = jsx! { <span className={styles::languageCode} data-flx="user.regional-format-selector.option-sample">{sample}</span> };
        let flx =
            ["user.regional-format-selector.option", "user.regional-format-selector.option-name", "user.regional-format-selector.option-details"];
        line(option.label.clone(), details, selected, compact, flx)
    });
    let render_option = with!((shown) move |(option, selected): (ComboboxOption, bool)| shown(&option, selected, false));
    let render_value = move |option: ComboboxOption| shown(&option, false, true);
    let filter = |(option, input): (ComboboxOption, Str)| {
        let code = match option.value.as_deref() {
            Some("language") | None => String::new(),
            Some("system") => time::system_locale(),
            Some(code) => code.to_owned(),
        };
        search_text(&format!("{} {code}", option.label)).contains(&search_text(input.trim()))
    };
    let change = |next: Option<Str>| {
        let regional_format = match next {
            Some(next) if &*next != "language" => base::wire::Field::Is(next),
            _ => base::wire::Field::Null,
        };
        let sent = state::user::user_settings_commands::update(base::wire::UserSettings { regional_format, ..Default::default() });
        view::spawn(async move { drop(sent.await) });
    };
    jsx! {
        <Combobox options={options.iter().map(|(option, _)| option.clone()).collect::<Vec<_>>()} value={regional.unwrap_or("language".into())}
            onChange={change} renderOption={render_option} renderValue={render_value} filterOption={filter} placeholder={tr!("Search formats…")}
            isSearchable openMenuOnFocus density={ComboboxDensity::Compact} className={styles::languageSelect}
            aria-label={tr!("Select regional format")} data-flx="user.regional-format-selector.combobox" />
    }
}

fn time_formats(locale: &str) -> Vec<RadioOption> {
    use time_format_types::*;
    let shown = |hour12: bool| Str::from(time::clock_time(sample_date(), locale, hour12));
    let own = shown(resolve_hour12(locale, AUTO, user_settings().timestamp_format()));
    vec![
        RadioOption::new(AUTO.to_string(), tr!("Auto")).desc(tr!("Regional format: {format}", format = own)),
        RadioOption::new(TWELVE_HOUR.to_string(), tr!("12-hour")).desc(shown(true)),
        RadioOption::new(TWENTY_FOUR_HOUR.to_string(), tr!("24-hour")).desc(shown(false)),
    ]
}

fn date_formats(locale: &str) -> Vec<RadioOption> {
    use timestamp_format_types::*;
    let example = |format: u32| -> Str {
        let hour12 = resolve_hour12(locale, user_settings().time_format(), format);
        match to_date_format_preset(format) {
            None => time::date_time(sample_date(), locale, hour12).into(),
            Some(preset) => time::preset_date_time(sample_date(), preset, locale, hour12, false).into(),
        }
    };
    vec![
        RadioOption::new(AUTO.to_string(), tr!("Auto")).desc(tr!("Regional format: {format}", format = example(AUTO))),
        RadioOption::new(ISO_8601.to_string(), tr!("ISO 8601")).desc(example(ISO_8601)),
        RadioOption::new(DAY_MONTH_YEAR.to_string(), tr!("Day first")).desc(example(DAY_MONTH_YEAR)),
        RadioOption::new(MONTH_DAY_YEAR.to_string(), tr!("Month first")).desc(example(MONTH_DAY_YEAR)),
    ]
}

#[component]
pub fn LanguageTab() -> Node {
    let locale = get_formatting_locale();
    jsx! {
        <SettingsTabContainer><SettingsTabContent>
            <SettingsSection id="language-settings" title={interface_language_descriptor()}>
                <div className={styles::languageControls} data-flx="user.language-tab.language-controls"><LanguageSelector /></div>
            </SettingsSection>
            <SettingsSection id="regional-format" title={tr!("Regional format")}>
                <div className={styles::languageControls} data-flx="user.language-tab.regional-format-controls">
                    <RegionalFormatSelector />
                    <p className={styles::noticeText} data-flx="user.language-tab.regional-format-help">
                        {tr!("Dates, times and numbers follow this format.")}
                    </p>
                </div>
            </SettingsSection>
            <SettingsSection id="time-format" title={said("Time format")}>
                <div className={styles::timeControls} data-flx="user.language-tab.time-controls">
                    <RadioGroup options={time_formats(&locale)} value={Str::from(user_settings().time_format().to_string())}
                        onChange={|value: Str| set_user!(time_format: value.parse().unwrap_or(0))} aria-label={tr!("Time format selection")}
                        data-flx="user.language-tab.radio-group.update" />
                </div>
            </SettingsSection>
            <SettingsSection id="date-format" title={tr!("Date format")}>
                <RadioGroup options={date_formats(&locale)} value={Str::from(user_settings().timestamp_format().to_string())}
                    onChange={|value: Str| set_user!(timestamp_format: value.parse().unwrap_or(0))} aria-label={tr!("Date format selection")}
                    data-flx="user.language-tab.radio-group.date-format" />
            </SettingsSection>
            <SettingsSection id="spellcheck" title={said("Spellcheck")}>
                <Switch label={tr!("Enable spellcheck")} value={spellcheck().enabled()} onChange={|on: bool| spellcheck().set_enabled(on)}
                    data-flx="user.language-tab.spellcheck-settings-section.switch.set-enabled" />
            </SettingsSection>
        </SettingsTabContent></SettingsTabContainer>
    }
}
