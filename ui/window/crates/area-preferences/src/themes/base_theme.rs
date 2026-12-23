// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/components/{BaseThemeSection,ThemeSelector,ThemeButton}.tsx

use base::{texts, tr};
use css::ThemeSelector as styles;
use icons::{ArrowsCounterClockwiseIcon, CheckIcon, Weight};
use ui::components::form::Switch;
use ui::dialogs::shared::SettingsSection;
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui::{FocusRing, Tooltip, TooltipPosition};
use ui_base::theme::{
    account_theme, rem_from_px, set_sync_across_devices, set_theme_preference, theme, theme_profile, ThemeType,
};
use view::prelude::*;

#[component]
pub fn BaseThemeSection() -> Node {
    let selected = theme_profile().theme_preference();
    let change = move |theme: ThemeType| {
        if theme != selected {
            set_theme_preference(theme);
        }
    };
    jsx! {
        <SettingsSection id="base-theme" title={tr!("Base theme")}>
            <ThemeSelector value={selected} onChange={change} />
            <Switch label={tr!("Sync theme across devices")}
                description={tr!("Theme changes sync to all your devices. Off keeps this device on its own theme.")}
                value={account_theme().sync_across_devices()} onChange={set_sync_across_devices}
                data-flx="theme-settings.base-theme-section.switch.set-sync-across-devices" />
        </SettingsSection>
    }
}

struct ThemeOption {
    theme: ThemeType,
    label: Str,
    tooltip: Str,
    background: &'static str,
    is_light: bool,
}

fn theme_options(system_prefers_dark: bool) -> [ThemeOption; 5] {
    ThemeType::ALL.map(|theme| {
        let (label, tooltip, background) = match theme {
            ThemeType::Dark => {
                (tr!("Dark theme"), tr!("Use dark theme"), "hsl(258, calc(10% * var(--saturation-factor)), 12.04%)")
            }
            ThemeType::DarkLegacy => (
                tr!("Dark (legacy) theme"),
                tr!("Use legacy dark theme (original neutral grey palette)"),
                "hsl(220, calc(13% * var(--saturation-factor)), 11.18%)",
            ),
            ThemeType::Coal => (tr!("Coal theme"), tr!("Use coal theme (pitch-black surfaces)"), "hsl(258, 10%, 2%)"),
            ThemeType::Light => (tr!("Light theme"), tr!("Use light theme"), "hsl(220, 10%, 98.5%)"),
            ThemeType::System if system_prefers_dark => (
                tr!("System theme"),
                tr!("System: dark theme (automatically sync with your system's dark/light preference)"),
                "hsl(258, calc(10% * var(--saturation-factor)), 5%)",
            ),
            ThemeType::System => (
                tr!("System theme"),
                tr!("System: light theme (automatically sync with your system's dark/light preference)"),
                "hsl(220, 10%, 98.5%)",
            ),
        };
        let is_light = theme == ThemeType::Light || (theme == ThemeType::System && !system_prefers_dark);
        ThemeOption { theme, label, tooltip, background, is_light }
    })
}

#[component]
fn ThemeSelector(value: ThemeType, on_change: Callback<ThemeType>) -> Node {
    let group = use_ref(|| None::<HtmlElement>);
    let theme_to_focus = use_ref(|| None::<ThemeType>);
    let change = move |theme: ThemeType| {
        if theme != value {
            theme_to_focus.set(Some(theme));
            on_change.call(theme);
        }
    };
    use_effect(value, move || {
        let Some(at) = theme_to_focus.get().and_then(|theme| ThemeType::ALL.iter().position(|known| *known == theme)) else { return };
        theme_to_focus.set(None);
        let buttons = group.get().and_then(|group| group.query_selector_all("[role=\"radio\"]").ok());
        let button = buttons.and_then(|buttons| buttons.get(at as u32)).and_then(|button| button.dyn_into::<HtmlElement>().ok());
        if let Some(button) = button {
            let _ = button.focus();
        }
    });
    let options = theme_options(theme().system_prefers_dark()).into_iter().map(|option| {
        let theme = option.theme;
        let key_down = with!((change) move |event: KeyboardEvent| {
            let key = event.key();
            if is_keyboard_activation_key(&key) {
                event.prevent_default();
                change(theme);
            } else if key == "ArrowRight" || key == "ArrowLeft" {
                event.prevent_default();
                let at = ThemeType::ALL.iter().position(|known| *known == value).unwrap_or(0);
                let step = if key == "ArrowRight" { 1 } else { ThemeType::ALL.len() - 1 };
                change(ThemeType::ALL[(at + step) % ThemeType::ALL.len()]);
            }
        });
        let click = with!((change) move || change(theme));
        jsx! {
            <Tooltip key={theme.as_str()} text={option.tooltip.clone()} position={TooltipPosition::Top} delay={200}>
                <div data-flx="user.appearance-tab.theme.theme-tab-content.div">
                    {theme_button(&option, value == theme, Callback::new(move |()| click()), Callback::new(key_down))}
                </div>
            </Tooltip>
        }
    });
    let options: Vec<Node> = options.collect();
    jsx! {
        <div ref={group} className={styles::themeButtonGroup} role="radiogroup" aria-label={texts::THEME}
            data-flx="user.appearance-tab.theme.theme-tab-content.theme-button-group">
            {options}
        </div>
    }
}

fn theme_button(option: &ThemeOption, is_selected: bool, on_click: Callback, on_key_down: Callback<KeyboardEvent>) -> Node {
    let kind = match (is_selected, option.is_light) {
        (true, _) => styles::themeButtonSelected,
        (_, true) => styles::themeButtonLight,
        _ => styles::themeButtonDark,
    };
    jsx! {
        <FocusRing offset={-2.0}>
            <button type="button" onClick={move || on_click.run()} onKeyDown={on_key_down} className={cx![styles::themeButton, kind]}
                style={style! { "background-color" => option.background }} role="radio" aria-checked={is_selected} aria-disabled={false}
                aria-label={&option.label} tabIndex={if is_selected { 0 } else { -1 }}
                data-flx="user.appearance-tab.theme.theme-button.radio.click.button">
                {(option.theme == ThemeType::System).then(|| jsx! {
                    <div className={styles::themeButtonIcon} aria-hidden="true" data-flx="user.appearance-tab.theme.theme-button.theme-button-icon">
                        <ArrowsCounterClockwiseIcon size={24} weight={Weight::Bold}
                            style={style! { "color" => if option.is_light { "#000000" } else { "#ffffff" } }}
                            data-flx="user.appearance-tab.theme.theme-tab-content.theme-options.arrows-counter-clockwise-icon" />
                    </div>
                })}
                {is_selected.then(|| jsx! {
                    <div className={styles::themeButtonCheckmark} aria-hidden="true"
                        data-flx="user.appearance-tab.theme.theme-button.theme-button-checkmark">
                        <CheckIcon weight={Weight::Bold} className={styles::themeButtonCheckmarkIcon} size={rem_from_px(12.0)}
                            data-flx="user.appearance-tab.theme.theme-button.theme-button-checkmark-icon" />
                    </div>
                })}
            </button>
        </FocusRing>
    }
}
