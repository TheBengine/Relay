// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/MyProfileTab.tsx and my_profile_tab/AccentColorPicker.tsx

//! Relay has one profile per person, names that stay, and shows nobody's local time: those parts are left out.

mod asset_state;
mod asset_uploader;
mod bio_editor;
mod bio_text;
mod profile_badge_settings;

use asset_state::{AssetState, Remote};
use asset_uploader::{AvatarUploader, BannerUploader};
use base::constants::account_tier_constants::tier_gated_actions::PROFILE_CUSTOMIZE;
use base::text::utf16_len;
use base::{tr, Id};
use bio_editor::{bio_flags, BioEditor};
use css::{AccentColorPicker as accent_styles, MyProfileTab as styles};
use editor::composer::blockquote_lines::drop_trailing_empty_blockquote_lines;
use editor::core::wide::Wide;
use profile_badge_settings::{use_profile_badge_preview, ProfileBadgeSettings};
use serde_json::json;
use state::slots::{ProfilePreview, PROFILE_PREVIEW};
use state::user::account_gates::can_perform;
use state::user::{own_profile_badges_commands, user_commands, user_profile_commands};
use state::{users, User};
use ui::color_picker::ColorPickerField;
use ui::commands::toast_commands;
use ui::components::form::{
    set_meaningful_form_value, use_form, use_form_submit, use_remote_form_reset, Form, Input, RemoteFormReset, Rules, SetValue,
};
use ui::dialogs::shared::{SettingsSection, SettingsTabContainer};
use ui::field;
use ui::state::{unsaved_changes, TabData, ToastProps, ToastType};
use view::prelude::*;

const TAB: &str = "my_profile";
const DEFAULT_ACCENT_COLOR: u32 = 0x4641d9;

#[derive(Clone, Default, PartialEq)]
struct Values {
    bio: String,
    global_name: String,
    pronouns: String,
    accent_color: Option<u32>,
    hidden_profile_badges: Vec<Str>,
}

/// What the server has of my profile.
#[derive(Clone, PartialEq)]
struct Saved {
    values: Values,
    avatar: Remote,
    banner: Remote,
}

fn saved(user: &User) -> Saved {
    let text = |text: Option<&Str>| text.map(Str::to_string).unwrap_or_default();
    let remote = |asset: Option<&Str>| Remote { user: Some(user.id), has_asset: asset.is_some_and(|hash| !hash.is_empty()) };
    Saved {
        values: Values {
            bio: text(user.bio.value()),
            global_name: text(user.global_name.as_ref()),
            pronouns: text(user.pronouns.value()),
            accent_color: user.accent_color.cloned(),
            hidden_profile_badges: user.hidden_profile_badges.cloned().unwrap_or_default(),
        },
        avatar: remote(user.avatar.as_ref()),
        banner: remote(user.banner.value()),
    }
}

fn some_text(text: &str) -> Option<&str> {
    (!text.is_empty()).then_some(text)
}

#[component]
pub fn MyProfileTab() -> Node {
    match users().current_user() {
        Some(user) => jsx! { <OwnProfile user={user} /> },
        None => Node::Empty,
    }
}

#[component]
fn OwnProfile(user: std::rc::Rc<User>) -> Node {
    let user_id: Id = user.id;
    let avatar = use_state(AssetState::default);
    let banner = use_state(AssetState::default);
    let bio = use_state(String::new);
    // The bio the field was last filled with, and how often that has happened.
    let filled = use_state(|| (Str::EMPTY, 0u32));
    let original_bio = use_ref(String::new);
    let saved_bio = use_ref(String::new);
    let form = use_form(Values::default);
    let is_locked = !can_perform(Some(&user), PROFILE_CUSTOMIZE, false).allowed || user.account_limited.or(false);

    let has_local_changes = form.is_dirty() || avatar.get().is_dirty() || banner.get().is_dirty();
    let has_unsaved_changes = !is_locked && has_local_changes;
    let RemoteFormReset { reset_to_remote_values, commit_remote_values } = use_remote_form_reset(
        form,
        user_id,
        Some(saved(&user)),
        Some(has_local_changes),
        |saved: &Saved| saved.values.clone(),
        move |saved, reason| {
            let text = saved.values.bio.clone();
            avatar.set(untracked(|| avatar.get()).applied(saved.avatar, reason));
            banner.set(untracked(|| banner.get()).applied(saved.banner, reason));
            saved_bio.set(text.clone());
            original_bio.set(text.clone());
            filled.update(|filled| *filled = (text.clone().into(), filled.1 + 1));
            bio.set(text);
        },
    );
    let actual_bio = bio.get();
    let is_filled = filled.get().1 > 0;
    use_effect((actual_bio.clone(), is_filled), with!((actual_bio) move || {
        if is_filled {
            let is_changed = actual_bio.trim() != original_bio.get().trim();
            set_meaningful_form_value(form, field!(bio), actual_bio, saved_bio.get(), is_changed);
        }
    }));

    let submit = use_form_submit(
        form,
        &["avatar", "banner", "bio", "global_name", "pronouns", "accent_color", "hidden_profile_badges"],
        "bio",
        with!((user) move |values: Values| {
            let (user, commit) = (user.clone(), commit_remote_values.clone());
            let (avatar, banner) = (untracked(|| avatar.get()).patch(), untracked(|| banner.get()).patch());
            async move {
                if is_locked {
                    return Ok(());
                }
                let mut update = json!({
                    "bio": some_text(&values.bio),
                    "global_name": some_text(&values.global_name),
                    "pronouns": some_text(&values.pronouns),
                    "accent_color": values.accent_color,
                });
                for (name, patch) in [("avatar", avatar), ("banner", banner)] {
                    if let Some(patch) = patch {
                        update[name] = json!(patch.as_deref());
                    }
                }
                let known = user.hidden_profile_badges.value();
                if known.is_some_and(|known| known.len() != values.hidden_profile_badges.len() || known.iter().any(|key| !values.hidden_profile_badges.contains(key))) {
                    update["hidden_profile_badges"] = json!(values.hidden_profile_badges.iter().map(Str::as_str).collect::<Vec<_>>());
                }
                let new_user = user_commands::update(&update).await?;
                user_profile_commands::clear_current_user_profiles();
                own_profile_badges_commands::refresh();
                let mut now = saved(&User::new(&new_user));
                if new_user.hidden_profile_badges.value().is_none() {
                    now.values.hidden_profile_badges = known.cloned().unwrap_or_default();
                }
                commit.call(now);
                toast_commands::create_toast(ToastProps::new(ToastType::Success, tr!("Profile updated")));
                Ok(())
            }
        }),
    );

    use_effect(has_unsaved_changes, move || unsaved_changes().set_unsaved_changes(TAB, has_unsaved_changes));
    let is_submitting = form.is_submitting();
    let on_save = use_latest(with!((submit) move |()| submit.run()));
    use_effect(is_submitting, move || {
        let data = TabData { on_reset: Some(reset_to_remote_values), on_save: Some(on_save), is_submitting, ..Default::default() };
        unsaved_changes().set_tab_data(TAB, data);
    });
    use_effect((), || {
        own_profile_badges_commands::refresh();
        || unsaved_changes().clear_unsaved_changes(TAB)
    });
    let announcement = use_state(|| Str::EMPTY);
    let flashes = unsaved_changes().flash_trigger(TAB);
    use_effect(flashes, move || {
        (flashes > 0).then(|| {
            announcement.set(tr!("You have unsaved changes. Save or reset before leaving."));
            Timer::after(1000, move || announcement.set(Str::EMPTY))
        })
    });

    let hidden_badges = form.watch(field!(hidden_profile_badges));
    let badge_preview = use_profile_badge_preview(&hidden_badges);
    let toggle_badge = move |(key, hide): (Str, bool)| {
        let mut hidden = form.values().hidden_profile_badges;
        hidden.retain(|known| *known != key);
        if hide {
            hidden.push(key);
        }
        form.set_value(field!(hidden_profile_badges), hidden, SetValue::DIRTY);
    };
    let change = move |asset: State<AssetState>, name: &'static str| Callback::new(move |url: Str| {
        asset.set(untracked(|| asset.get()).uploaded(url));
        form.clear_error(name);
    });
    let clear = move |asset: State<AssetState>| Callback::new(move |()| asset.set(untracked(|| asset.get()).cleared()));
    let bio_text = |wire: &Wide| drop_trailing_empty_blockquote_lines(wire, bio_flags()).text();

    let (filled_bio, hydration) = filled.get();
    let (avatar_now, banner_now) = (avatar.get(), banner.get());
    let accent_color = form.watch(field!(accent_color));
    let preview = ProfilePreview {
        user: user.clone(),
        avatar_url: avatar_now.preview_url.clone(),
        banner_url: banner_now.preview_url.clone(),
        has_cleared_avatar: avatar_now.has_cleared,
        has_cleared_banner: banner_now.has_cleared,
        bio: actual_bio.clone().into(),
        pronouns: Some(form.watch(field!(pronouns)).into()),
        accent_color,
        global_name: Some(form.watch(field!(global_name)).into()),
        badges: badge_preview.value.as_ref().map(|preview| preview.profile_badges.clone()),
    };
    jsx! {
        <>
            <output aria-live="assertive" aria-atomic="true" className={styles::srOnly} data-flx="user.my-profile-tab.my-profile-tab-component.sr-only">
                {announcement.get()}
            </output>
            <SettingsTabContainer>
                <Form onSubmit={submit} aria-label={tr!("Profile customisation form")} data-flx="user.my-profile-tab.my-profile-tab-component.form.submit">
                    <SettingsSection id="profile-customization" title={tr!("Profile customisation")}
                        description={tr!("Edit your profile appearance and see a live preview")}>
                        <div className={styles::contentLayout} data-flx="user.my-profile-tab.my-profile-tab-component.content-layout">
                            <div className={styles::formColumn} data-flx="user.my-profile-tab.my-profile-tab-component.form-column">
                                <div data-flx="user.my-profile-tab.my-profile-tab-component.div--2">
                                    <Input data-flx="user.my-profile-tab.my-profile-tab-component.input--2"
                                        {..form.register(field!(global_name), Rules::new())} label={tr!("Display name")}
                                        placeholder={user.username.clone()} maxLength="32" error={form.error("global_name")} disabled={is_locked} />
                                </div>
                                <div data-flx="user.my-profile-tab.my-profile-tab-component.div--3">
                                    <Input data-flx="user.my-profile-tab.my-profile-tab-component.input--3"
                                        {..form.register(field!(pronouns), Rules::new())} label={tr!("Pronouns")} maxLength="40"
                                        error={form.error("pronouns")} disabled={is_locked} />
                                </div>
                                <div data-flx="user.my-profile-tab.my-profile-tab-component.div--4">
                                    <AvatarUploader hasAvatar={avatar_now.has_asset()} onChange={change(avatar, "avatar")} onClear={clear(avatar)}
                                        disabled={is_locked} errorMessage={form.error("avatar")} />
                                </div>
                                <div data-flx="user.my-profile-tab.my-profile-tab-component.div--5">
                                    <BannerUploader hasBanner={banner_now.has_asset()} onChange={change(banner, "banner")} onClear={clear(banner)}
                                        disabled={is_locked} errorMessage={form.error("banner")} />
                                </div>
                                <div className="" data-flx="user.my-profile-tab.my-profile-tab-component.opacity-half">
                                    <div data-flx="user.my-profile-tab.accent-color-picker.div">
                                        <ColorPickerField label={tr!("Accent colour")}
                                            description={tr!("Customises the border and banner colour on your profile")}
                                            descriptionClassName={styles::inputFooter} value={accent_color.unwrap_or(DEFAULT_ACCENT_COLOR)}
                                            onChange={move |colour: u32| form.set_value(field!(accent_color), Some(colour), SetValue::DIRTY)}
                                            defaultValue={DEFAULT_ACCENT_COLOR} isDefaultValue={accent_color.is_none()}
                                            onReset={move || form.set_value(field!(accent_color), None, SetValue::DIRTY)} disabled={is_locked} />
                                        {form.error("accent_color").map(|error| jsx! {
                                            <p className={accent_styles::errorMessage} data-flx="user.my-profile-tab.accent-color-picker.error-message">{error}</p>
                                        })}
                                    </div>
                                </div>
                                <div className="" data-flx="user.my-profile-tab.my-profile-tab-component.opacity-half--2">
                                    <BioEditor initialValue={filled_bio} hydration={hydration} disabled={is_locked} errorMessage={form.error("bio")}
                                        onChange={move |wire: Wide| bio.set(bio_text(&wire))}
                                        onHydrated={move |wire: Wide| { original_bio.set(bio_text(&wire)); bio.set(bio_text(&wire)); }}
                                        placeholder={tr!("Doc, I'm from the future. I came here in a time machine that you invented. Now, I need your help to get back to the year 1985.")}
                                        actualLength={utf16_len(&actual_bio) as i32} actualMaxLength={user.max_bio_length() as i32} />
                                </div>
                            </div>
                            <div className={styles::previewColumn} data-flx="user.my-profile-tab.my-profile-tab-component.preview-column">
                                {PROFILE_PREVIEW.call(preview)}
                            </div>
                        </div>
                    </SettingsSection>
                    <ProfileBadgeSettings preview={badge_preview} hidden={hidden_badges} disabled={is_locked} onToggleHidden={toggle_badge} />
                </Form>
            </SettingsTabContainer>
        </>
    }
}
