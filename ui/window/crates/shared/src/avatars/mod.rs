// SPDX-License-Identifier: AGPL-3.0-or-later

//! Pictures of people and communities: `ui::components::BaseAvatar` with what the stores know.

mod avatar;
mod avatar_stack;
pub mod avatar_stack_geometry;
mod avatar_with_presence;
mod guild_icon;
mod list_status_aware_avatar;
mod mock_avatar;
mod status_aware_avatar;

pub use avatar::Avatar;
pub use avatar_stack::{AvatarStack, StackedAvatar};
pub use avatar_with_presence::AvatarWithPresence;
pub use markdown::guild_acronym::GuildAcronym;
pub use guild_icon::GuildIcon;
pub use list_status_aware_avatar::ListStatusAwareAvatar;
pub use mock_avatar::MockAvatar;
pub use status_aware_avatar::StatusAwareAvatar;

use state::member::guild_member::GuildMember;
use state::user::avatar_utils::{get_guild_member_display_avatar_url, get_user_avatar_url};
use state::User;
use ui::utils::image_cache_utils::load_image;
use view::prelude::*;

/// The picture of a person in a community, else their own. A size of the page, not of the picture.
fn display_avatar_url(user: &User, member: Option<&GuildMember>, animated: bool, size: f64) -> Str {
    let avatar = user.avatar.as_deref();
    match member {
        Some(member) => get_guild_member_display_avatar_url(
            member.guild_id,
            user.id,
            avatar,
            member.avatar.as_deref(),
            member.is_avatar_unset(),
            animated,
            Some(size),
        ),
        None => get_user_avatar_url(user.id, avatar, animated, Some(size)),
    }
}

/// Loads the moving picture as soon as `wanted`; answers whether `url` has come.
fn use_loaded_picture(url: Option<Str>, wanted: bool) -> (bool, Callback<Str>) {
    let loaded = use_state(|| None::<Str>);
    use_effect(
        (url.clone(), wanted),
        with!((url) move || {
            let url = url.filter(|_| wanted)?;
            let call_off = load_image(&url, with!((url) move || loaded.set(Some(url.clone()))), || ());
            Some(move || call_off())
        }),
    );
    (url.is_some() && loaded.get() == url, Callback::new(move |url| loaded.set(Some(url))))
}
