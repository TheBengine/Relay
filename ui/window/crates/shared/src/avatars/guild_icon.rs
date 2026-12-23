// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/popouts/GuildIcon.tsx

use super::{use_loaded_picture, GuildAcronym};
use crate::use_hover::use_hover;
use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use base::Id;
use css::GuildIcon as styles;
use state::user::avatar_utils::get_guild_icon_url;
use ui::utils::use_image_recovery::use_recovering_background_image_url;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// The picture of a community, or its letters. Attributes (the source's `containerProps`) go to the element.
#[component]
pub fn GuildIcon(
    id: Id,
    name: Str,
    icon: Option<Str>,
    class_name: Option<Str>,
    size_px: Option<f64>,
    #[rest] rest: Attrs,
) -> Node {
    let (hover_ref, is_hovering) = use_hover();
    let url = |animated: bool| get_guild_icon_url(id, icon.as_deref(), animated, None);
    let icon_url = url(false);
    let hover_icon_url = Some(url(true)).filter(|url| !url.is_empty());
    let is_animatable = hover_icon_url.as_ref().is_some_and(|url| *url != icon_url);
    let animation_allowed = use_should_animate(ShouldAnimateKind::GuildIcon, is_animatable, is_hovering, false);
    let (is_animated_loaded, _) = use_loaded_picture(hover_icon_url.clone(), animation_allowed);
    let paintable_icon_url = use_recovering_background_image_url(icon_url);
    let painted_url = paintable_icon_url
        .map(|still| hover_icon_url.filter(|_| animation_allowed && is_animated_loaded).unwrap_or(still))
        .filter(|url| !url.is_empty());
    let style = style! {
        "--guild-icon-size" => size_px.map(rem_from_px),
        "--guild-icon-image" => painted_url.as_ref().map(|url| format!("url({url})")),
    };
    let attrs = Attrs::new().refer(hover_ref).set("data-flx", "guild.guild-icon.container").merge(rest);
    jsx! {
        <div className={cx![styles::container, class_name, (painted_url.is_none(), styles::containerNoIcon)]} {..attrs} style={style}>
            {painted_url.is_none().then(|| jsx! { <GuildAcronym name={name} dataFlx={Some(Str::Static("guild.guild-icon.acronym"))} /> })}
        </div>
    }
}
