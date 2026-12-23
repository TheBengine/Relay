// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/my_profile_tab/ProfileBadgeSettings.tsx
// and user/hooks/useOwnProfileBadges.ts

//! The settings of bought badges (dates, counts, masks) are left out: Relay sells none.

use base::wire::{ProfileBadgePreviewRequest, ProfileBadgePreviewResponse, ProfileBadgeResponse};
use base::{texts, tr};
use css::ProfileBadgeSettings as styles;
use host::log::Logger;
use icons::{MagnifyingGlassIcon, Weight};
use state::user::own_profile_badges_commands::{is_profile_badge_key, profile_badge_settings_key, saved_profile_badge_settings_key};
use state::user::profile_utils::profile_badge_image_url;
use state::user::user_profile_commands::preview_badges;
use state::{own_profile_badges, users};
use std::rc::Rc;
use ui::components::form::{Input, Switch};
use ui::components::spinner::Spinner;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use ui_base::hooks::{use_debounced_async_resource, ResourceStatus};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const LOGGER: Logger = Logger::new("useOwnProfileBadges");
const PREVIEW_DEBOUNCE_MS: i32 = 250;
const FILTER_THRESHOLD: usize = 20;

#[derive(Clone, PartialEq)]
pub struct BadgePreview {
    pub has_failed: bool,
    pub value: Option<Rc<ProfileBadgePreviewResponse>>,
    pub retry: Callback,
}

/// What others would see with these badges hidden.
pub fn use_profile_badge_preview(hidden: &[Str]) -> BadgePreview {
    let attempt = use_state(|| 0u32);
    let mut hidden: Vec<Str> = hidden.iter().filter(|key| is_profile_badge_key(key)).cloned().collect();
    hidden.sort();
    let settings = ProfileBadgePreviewRequest { hidden_profile_badges: Some(hidden).into() };
    let user = users().current_user();
    let badges = own_profile_badges();
    let stored = badges.value_for(user.as_ref().map(|user| user.id));
    let is_saved = user.is_some_and(|user| {
        let saved = saved_profile_badge_settings_key(&user);
        let is_known = if stored.is_some() { badges.settings_key().as_ref() == Some(&saved) } else { badges.loading() };
        profile_badge_settings_key(&settings) == saved && is_known
    });
    let input = (!is_saved).then(|| (settings, attempt.get()));
    let preview = use_debounced_async_resource(
        input,
        PREVIEW_DEBOUNCE_MS,
        |(settings, _), _| async move { preview_badges(&settings, None).await.map(Rc::new) },
        |error: host::http::Error, _| LOGGER.warn(format!("Failed to preview profile badges: {}", error.text())),
    );
    let retry = use_callback((), move |()| attempt.update(|attempt| *attempt += 1));
    if is_saved {
        return BadgePreview { has_failed: false, value: stored, retry };
    }
    let has_failed = preview.as_ref().is_some_and(|preview| preview.status == ResourceStatus::Failed);
    BadgePreview { has_failed, value: preview.and_then(|preview| preview.value).or(stored), retry }
}

#[component]
fn BadgeArt(badge: ProfileBadgeResponse) -> Node {
    match profile_badge_image_url(&badge) {
        None => jsx! { <span className={styles::caption} aria-hidden="true" data-flx="user.profile-badge-settings.caption">{badge.caption}</span> },
        Some(url) => {
            let size = badge.aspect_ratio.map(|ratio| style! { "width" => "auto", "aspect-ratio" => ratio.to_string() });
            jsx! { <img src={url} alt="" decoding="async" className={styles::art} style={size.unwrap_or_default()} data-flx="user.profile-badge-settings.art" /> }
        }
    }
}

#[component]
fn BadgeList(badges: Vec<ProfileBadgeResponse>, hidden: Vec<Str>, disabled: bool, on_toggle_hidden: Callback<(Str, bool)>) -> Node {
    let prefix = use_id();
    let filter = use_state(String::new);
    let needle = filter.get().trim().to_lowercase();
    let is_long = badges.len() > FILTER_THRESHOLD;
    let shown: Vec<_> = badges.into_iter().filter(|badge| badge.label.to_lowercase().contains(&needle)).collect();
    let count = shown.len();
    let label = tr!("Filter badges");
    jsx! {
        <>
            {is_long.then(|| jsx! {
                <div className={styles::filter} data-flx="user.profile-badge-settings.filter">
                    <Input placeholder={label.clone()} aria-label={label} value={filter.get()}
                        leftIcon={jsx! { <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="user.profile-badge-settings.filter-icon" /> }}
                        onChange={move |e: AnyEvent| filter.set(e.value())} data-flx="user.profile-badge-settings.filter-input" />
                    <span className={styles::srOnly} aria-live="polite" data-flx="user.profile-badge-settings.filter-results">
                        {(!needle.is_empty()).then(|| tr!("{count, plural, one {# badge matches} other {# badges match}}", count))}
                    </span>
                </div>
            })}
            {(count == 0).then(|| jsx! {
                <p className={styles::note} data-flx="user.profile-badge-settings.no-match">{tr!("No badges match.")}</p>
            })}
            <ul className={styles::list} data-flx="user.profile-badge-settings.list">
                {shown.into_iter().map(|badge| {
                    let key = badge.key.clone();
                    let id = Str::from(format!("{prefix}-{key}"));
                    let toggle = with!((on_toggle_hidden, key) move |shown: bool| on_toggle_hidden.call((key.clone(), !shown)));
                    jsx! {
                        <li key={key.clone()} className={styles::item} data-flx="user.profile-badge-settings.item">
                            <div className={styles::row} data-flx="user.profile-badge-settings.row">
                                <label htmlFor={id.clone()} className={styles::rowLabel} data-flx="user.profile-badge-settings.row-label">
                                    <span className={styles::artSlot} data-flx="user.profile-badge-settings.art-slot"><BadgeArt badge={badge.clone()} /></span>
                                    <span className={styles::label} dir="auto" data-flx="user.profile-badge-settings.label">{badge.label.clone()}</span>
                                </label>
                                <Switch id={id} value={!hidden.contains(&key)} onChange={toggle} disabled={disabled} compact
                                    ariaLabel={tr!("Show {badgeLabel} on your profile", badgeLabel = badge.label)}
                                    data-flx="user.profile-badge-settings.switch" />
                            </div>
                        </li>
                    }
                }).collect::<Vec<_>>()}
            </ul>
        </>
    }
}

#[component]
pub fn ProfileBadgeSettings(preview: BadgePreview, hidden: Vec<Str>, disabled: bool, on_toggle_hidden: Callback<(Str, bool)>) -> Node {
    let BadgePreview { has_failed, value, retry } = preview;
    let body = match value.map(|value| value.own_badges.clone()) {
        None if has_failed => jsx! {
            <div className={styles::status} data-flx="user.profile-badge-settings.failed">
                <p className={styles::note} data-flx="user.profile-badge-settings.failed-text">{tr!("Your badges couldn't be loaded.")}</p>
                <Button variant={ButtonVariant::Secondary} small onClick={move || retry.run()} data-flx="user.profile-badge-settings.retry">
                    {texts::TRY_AGAIN}
                </Button>
            </div>
        },
        None => jsx! { <Spinner data-flx="user.profile-badge-settings.spinner" /> },
        Some(badges) if badges.is_empty() => jsx! {
            <p className={styles::note} data-flx="user.profile-badge-settings.empty">{tr!("You don't have any badges yet.")}</p>
        },
        Some(badges) => jsx! { <BadgeList badges={badges} hidden={hidden} disabled={disabled} onToggleHidden={on_toggle_hidden} /> },
    };
    jsx! {
        <SettingsSection id="profile-badges" title={tr!("Badges")} description={tr!("Choose which badges other people see on your profile.")}>
            {body}
        </SettingsSection>
    }
}
