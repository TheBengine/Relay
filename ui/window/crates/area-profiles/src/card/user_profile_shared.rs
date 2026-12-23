// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/popouts/UserProfileShared.tsx, UserProfileDataWarning.tsx and
// LimitedProfileNotice.tsx. Relay knows neither when somebody joined nor connected accounts.

use super::role_management::{AddRoleButton, RoleList};
use base::{tr, Id};
use css::{Markup as markup, UserProfileShared as styles};
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use state::user::date_formatting::should_use_12_hour_format;
use state::user::locale_utils::get_formatting_locale;
use state::user::profile::Profile;
use state::GuildRole;
use std::rc::Rc;
use ui::warning_alert::WarningAlert;
use ui::Trans;
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

#[component]
pub fn UserProfileDataWarning() -> Node {
    jsx! { <WarningAlert data-flx="user.user-profile-data-warning.warning-alert"><Trans>"Unable to load profile banner, badges, and bio."</Trans></WarningAlert> }
}

#[component]
pub fn LimitedProfileNotice() -> Node {
    jsx! {
        <WarningAlert data-flx="user.limited-profile-notice.warning-alert">
            <Trans>"This user has limited their profile. Some details are hidden from people who aren't their friends."</Trans>
        </WarningAlert>
    }
}

/// With `on_show_more` only the beginning, and a button when there is more.
#[component]
pub fn UserProfileBio(profile: Rc<Profile>, on_show_more: Option<Callback>) -> Node {
    let bio = profile.get_effective_profile().bio.unwrap_or_default();
    let bio_ref = use_ref(|| None::<HtmlElement>);
    let truncated = use_state(|| false);
    let looks = on_show_more.is_some() && !bio.is_empty();
    let check = move |()| {
        let overflows = |element: HtmlElement| {
            element.scroll_height() - element.client_height() > 1 || element.scroll_width() - element.client_width() > 1
        };
        truncated.set(looks && bio_ref.get().is_some_and(overflows));
    };
    use_layout_effect((bio.clone(), looks), move || check(()));
    use_effect((bio.clone(), looks), move || {
        let element = bio_ref.get().filter(|_| looks)?;
        let frame = Rc::new(std::cell::RefCell::new(None::<Frame>));
        Some(ResizeWatch::new(&[&element], move |_| {
            *frame.borrow_mut() = Some(Frame::next(move |_| check(())));
        }))
    });
    if bio.is_empty() {
        return Node::Empty;
    }
    let options = MarkdownOptions {
        guild_id: profile.guild_id,
        disable_emoji_info_card: true,
        ..MarkdownOptions::of(MarkdownContext::RestrictedUserBio)
    };
    jsx! {
        <section className={styles::bioContainer} aria-label={tr!("About me")}
            data-flx="user.user-profile-shared.user-profile-bio.bio-container">
            <div ref={bio_ref}
                className={cx![markup::markup, markup::bio, markup::mutedSpoilerContext, (on_show_more.is_some(), styles::bioClamped)]}
                data-flx="user.user-profile-shared.user-profile-bio.bio-clamped">
                <SafeMarkdown content={bio} options={options} />
            </div>
            {on_show_more.filter(|_| truncated.get()).map(|show_more| jsx! {
                <FocusRing offset={-2}>
                    <button type="button" onClick={show_more} className={styles::viewFullButton}
                        data-flx="user.user-profile-shared.user-profile-bio.view-full-button.show-more">
                        <Trans>"View full profile"</Trans>
                    </button>
                </FocusRing>
            })}
        </section>
    }
}

fn offset_difference(minutes: i32) -> Str {
    if minutes == 0 {
        return tr!("Same time as you");
    }
    let absolute = minutes.abs();
    let (hours, rest) = (absolute / 60, absolute % 60);
    let duration = match (hours, rest) {
        (0, _) => tr!("{minutes, plural, one {# minute} other {# minutes}}", minutes = rest),
        (_, 0) => tr!("{hours, plural, one {# hour} other {# hours}}", hours = hours),
        _ => tr!(
            "{hours, plural, one {# hour} other {# hours}} {minutes, plural, one {# minute} other {# minutes}}",
            hours = hours,
            minutes = rest
        ),
    };
    if minutes > 0 { tr!("{duration} ahead of you", duration = duration) } else { tr!("{duration} behind you", duration = duration) }
}

fn local_time(offset_minutes: i32) -> Str {
    let locale = get_formatting_locale();
    let options = js_sys::Object::new();
    let set = |name: &str, value: wasm_bindgen::JsValue| drop(js_sys::Reflect::set(&options, &name.into(), &value));
    set("hour", "numeric".into());
    set("minute", "2-digit".into());
    set("hour12", should_use_12_hour_format(&locale).into());
    set("timeZone", "UTC".into());
    let there = js_sys::Date::new(&(js_sys::Date::now() + f64::from(offset_minutes) * 60_000.0).into());
    String::from(there.to_locale_time_string_with_options(&locale, &options)).into()
}

#[component]
pub fn UserProfileTimezoneInfo(profile: Rc<Profile>) -> Node {
    let offset = profile.timezone_offset;
    let tick = use_state(|| 0u32);
    tick.get();
    use_effect(offset, move || offset.map(|_| Timer::every(30_000, move || tick.update(|tick| *tick += 1))));
    let Some(offset) = offset else { return Node::Empty };
    let own = -js_sys::Date::new_0().get_timezone_offset() as i32;
    jsx! {
        <div className={styles::timeZoneContainer} data-flx="user.user-profile-shared.user-profile-timezone-info.container">
            <span className={styles::timeZoneTitle} data-flx="user.user-profile-shared.user-profile-timezone-info.title">
                {tr!("Local time")}
            </span>
            <span className={styles::timeZoneTime} data-flx="user.user-profile-shared.user-profile-timezone-info.time">
                {local_time(offset)}
            </span>
            <span className={styles::timeZoneDifference} data-flx="user.user-profile-shared.user-profile-timezone-info.difference">
                {offset_difference(offset - own)}
            </span>
        </div>
    }
}

#[component]
pub fn UserProfileRoles(profile: Rc<Profile>, user_id: Id, member_roles: Vec<Rc<GuildRole>>, can_manage_roles: bool) -> Node {
    let Some(guild) = profile.guild().filter(|_| profile.guild_member().is_some()) else { return Node::Empty };
    if member_roles.is_empty() && !can_manage_roles {
        return Node::Empty;
    }
    let list = if member_roles.is_empty() {
        jsx! {
            <span className={styles::rolesEmpty} data-flx="user.user-profile-shared.user-profile-roles.roles-empty">
                <Trans>"This user has no roles in this community."</Trans>
            </span>
        }
    } else {
        jsx! { <RoleList guildId={guild.id} userId={user_id} roles={member_roles} canManage={can_manage_roles} /> }
    };
    jsx! {
        <div className={styles::rolesContainer} data-flx="user.user-profile-shared.user-profile-roles.roles-container">
            <div className={styles::rolesHeader} data-flx="user.user-profile-shared.user-profile-roles.roles-header">
                <span className={styles::rolesTitle} data-flx="user.user-profile-shared.user-profile-roles.roles-title">{tr!("Roles")}</span>
                {can_manage_roles.then(|| jsx! { <AddRoleButton guildId={guild.id} userId={user_id} /> })}
            </div>
            {list}
        </div>
    }
}
