// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/popouts/GuildIcon.tsx

use crate::guild_acronym::GuildAcronym;
use crate::use_hover::use_hover;
use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use base::Id;
use css::GuildIcon as styles;
use state::user::avatar_utils::get_guild_icon_url;
use ui::theme::rem_from_px;
use ui::utils::image_cache_utils::load_image;
use ui::utils::use_image_recovery::use_recovering_background_image_url;
use view::prelude::*;

/// The picture of a community, moving under the pointer, or its letters.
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
    let icon = icon.filter(|icon| !icon.is_empty());
    let still = icon.as_ref().map(|icon| get_guild_icon_url(id, Some(icon), false, None)).unwrap_or_default();
    let moving = icon.as_ref().map(|icon| get_guild_icon_url(id, Some(icon), true, None)).unwrap_or_default();
    let is_animatable = !moving.is_empty() && moving != still;
    let may_animate = use_should_animate(ShouldAnimateKind::GuildIcon, is_animatable, is_hovering, false);
    let loaded = use_state(Str::default);
    let is_loaded = !moving.is_empty() && loaded.get() == moving;
    use_effect((may_animate, moving.clone(), is_loaded), with!((moving) move || {
        (may_animate && !moving.is_empty() && !is_loaded).then(|| {
            let call_off = load_image(&moving.clone(), move || loaded.set(moving.clone()), || ());
            Cleanup::new(move || call_off())
        })
    }));
    let paintable = use_recovering_background_image_url(still).filter(|url| !url.is_empty());
    let painted = paintable.map(|still| if may_animate && is_loaded { moving } else { still });
    let has_picture = painted.is_some();
    let vars = style! {
        "--guild-icon-size" => size_px.map(rem_from_px),
        "--guild-icon-image" => painted.map(|url| format!("url({url})")),
    };
    jsx! {
        <div
            ref={hover_ref}
            className={cx![styles::container, class_name, (!has_picture, styles::containerNoIcon)]}
            data-flx="guild.guild-icon.container"
            {..rest}
            style={vars}
        >
            {(!has_picture).then(|| jsx! { <GuildAcronym name={name} dataFlx={Some(Str::Static("guild.guild-icon.acronym"))} /> })}
        </div>
    }
}
