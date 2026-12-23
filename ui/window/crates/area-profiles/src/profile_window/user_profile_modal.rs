// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/UserProfileModal.tsx and user_profile_modal/ProfileModalContent.tsx

use super::actions::ProfileActions;
use super::media_header::ProfileMediaHeader;
use super::profile_body::ProfileBody;
use super::Preview;
use crate::card::loading_skeleton::UserProfileLoadingSkeleton;
use crate::card::surface_state::use_user_profile_surface_state;
use crate::popout::use_member_presence;
use base::wire::{self, Field};
use base::{tr, Id};
use css::UserProfileModal as styles;
use state::theme::accent_color_utils::get_user_accent_color;
use state::user::nickname_utils::format_tag_for_streamer_mode;
use state::user::profile::Profile;
use state::user::profile_guild_membership::*;
use state::user::profile_utils::create_mock_profile;
use state::{users, User};
use std::rc::Rc;
use ui::dialogs::{modal, ModalSize};
use view::prelude::*;
use view::web::HtmlTextAreaElement;

/// Stands for somebody nobody knows yet.
fn unknown_user(user_id: Id) -> Rc<User> {
    Rc::new(User::new(&wire::User {
        id: user_id,
        username: Field::Is(user_id.to_string().into()),
        discriminator: Field::Is("0000".into()),
        ..Default::default()
    }))
}

fn without_community(profile: &Profile) -> Rc<Profile> {
    let cleared = wire::ProfileWire { guild_member_profile: Field::Null, ..Default::default() };
    Rc::new(profile.with_updates(&cleared).with_guild_id(None))
}

#[component]
pub fn UserProfileModal(user_id: Id, guild_id: Option<Id>, auto_focus_note: bool, preview: Option<Preview>) -> Node {
    let is_preview = preview.is_some();
    let known = preview.as_ref().map(|preview| preview.user.clone()).or_else(|| users().get_user(user_id));
    let user = use_memo((known.clone(), user_id), || known.unwrap_or_else(|| unknown_user(user_id)));
    let previewed = preview.as_ref().map(|preview| preview.profile.clone());
    let fallback = use_memo((user.clone(), previewed.clone()), || {
        previewed.unwrap_or_else(|| Rc::new(create_mock_profile(&user, Default::default())))
    });
    let surface = use_user_profile_surface_state(user_id, guild_id, !is_preview, fallback.clone());
    use_member_presence(user_id, guild_id, is_preview, false);
    let shows_global = use_state(|| false);
    let note_ref = use_ref(|| None::<HtmlTextAreaElement>);

    let profile = surface.profile.clone();
    let has_guild_profile = profile.as_ref().is_some_and(|profile| profile.guild_id.is_some() && profile.guild_member_profile.is_some());
    let is_global_view = shows_global.get() && has_guild_profile;
    let display_profile = profile.map(|profile| if is_global_view { without_community(&profile) } else { profile });
    let shown = display_profile.clone().unwrap_or(fallback);
    let display_guild_id = guild_id.filter(|_| !is_global_view);
    let membership = resolve_profile_guild_membership(display_profile.as_deref(), display_guild_id, Some(user_id), display_profile.is_some());
    let of_profile = display_profile.as_ref().and_then(|profile| profile.guild_id);
    let display_name = get_profile_membership_display_name(&user, &membership, of_profile.or(display_guild_id));
    let overrides = preview.map(|preview| preview.overrides).unwrap_or_default();
    let menu_context = {
        let member_profile = display_profile.as_ref().and_then(|profile| profile.guild_member_profile.clone());
        to_profile_display_context(user.clone(), display_profile, &membership, member_profile)
    };
    let context = {
        let membership = resolve_profile_guild_membership(Some(&shown), None, None, false);
        to_profile_display_context(user.clone(), Some(shown.clone()), &membership, shown.guild_member_profile.clone())
    };
    let accent_color = shown.get_effective_profile().accent_color;
    let border_color = get_user_accent_color(&user, overrides.preview_accent_color.or(accent_color));
    let toggle_view = has_guild_profile.then(|| Callback::new(move |()| shows_global.update(|shows| *shows = !*shows)));
    let actions = jsx! {
        <ProfileActions user={&user} guildId={guild_id} displayName={display_name} isPreview={is_preview} context={menu_context}
            overrides={&overrides} showsGlobal={shows_global.get()} onToggleView={toggle_view} />
    };
    let content = if surface.shows_skeleton() {
        jsx! { <UserProfileLoadingSkeleton isModal /> }
    } else {
        jsx! {
            <>
                <ProfileMediaHeader key={format!("header-{}", user.id)} context={context} overrides={overrides} bannerColor={get_user_accent_color(&user, accent_color)}
                    hidesBanner={Some(user.id) == Id::parse("0")} actions={actions} />
                <ProfileBody key={format!("body-{}", user.id)} profile={shown} user={&user} autoFocusNote={auto_focus_note} noteRef={note_ref}
                    showProfileDataWarning={surface.load_error} />
            </>
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Medium} centered initialFocusRef={auto_focus_note.then_some(note_ref)} className={styles::modalRoot}
            data-flx="user.user-profile-modal.modal-root">
            <modal::ScreenReaderLabel text={tr!("User profile: {tag}", tag = format_tag_for_streamer_mode(&user.tag()))} />
            <div className={styles::modalContainer} style={style! { "border-color" => border_color }} data-flx="user.user-profile-modal.div">
                {content}
            </div>
        </modal::Root>
    }
}
