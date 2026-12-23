// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/RoleIcon.tsx

use base::tr;
use base::unicode_emojis::{to_code_points, unicode_emojis};
use css::RoleIcon as styles;
use markdown::lookup::lookup;
use state::user::avatar_utils::get_role_icon_url;
use state::GuildRole;
use std::rc::Rc;
use ui::Tooltip;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// The small picture of a role beside a name; `size` is 16, 20 or 40.
#[component]
pub fn RoleIcon(role: Rc<GuildRole>, size: u32, decorative: bool, class_name: Option<Str>) -> Node {
    let failed_src = use_state(|| None::<Str>);
    let has_icon = role.icon.as_ref().is_some_and(|icon| !icon.is_empty());
    let src: Str = if has_icon {
        get_role_icon_url(role.id, role.icon.as_deref(), f64::from(size))
    } else if let Some(emoji) = role.unicode_emoji.as_ref().filter(|emoji| !emoji.is_empty()) {
        lookup().unicode_emoji_url(&to_code_points(&unicode_emojis().normalize_name_to_surrogate(emoji))).unwrap_or_default()
    } else {
        Str::EMPTY
    };
    if src.is_empty() || failed_src.with(|failed| failed.as_ref() == Some(&src)) {
        return Node::Empty;
    }
    let image_size = match size {
        _ if has_icon => size,
        16 => 14,
        20 => 18,
        _ => 36,
    };
    let square = |size: u32| style! { "width" => rem_from_px(size), "height" => rem_from_px(size) };
    let label = (!decorative).then(|| tr!("Role icon, {roleName}", roleName = &role.name));
    let failing = src.clone();
    let icon = jsx! {
        <span className={cx![styles::roleIcon, class_name]} style={square(size)} aria-hidden={decorative.then_some("true")}
            role={(!decorative).then_some("img")} aria-label={label} data-flx="guild.role-icon.role-icon">
            <img src={src} alt="" style={square(image_size)} draggable="false" loading="lazy" className={styles::roleIconImage}
                onError={move || failed_src.set(Some(failing.clone()))} data-flx="guild.role-icon.role-icon-image" />
        </span>
    };
    if decorative {
        return icon;
    }
    jsx! { <Tooltip text={&role.name} ariaHidden>{icon}</Tooltip> }
}
