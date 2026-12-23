// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/GuildAcronym.tsx

use css::GuildAcronym as styles;
use state::guild::guild_acronym_utils::{get_fitted_guild_acronym_font_scale, get_guild_acronym, GUILD_ACRONYM_FALLBACK};
use view::prelude::*;

/// The letters a community has instead of a picture.
#[component]
pub fn GuildAcronym(name: Str, class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    let (acronym, scale) = use_memo(name.clone(), || {
        let acronym = Some(get_guild_acronym(&name)).filter(|acronym| !acronym.is_empty());
        let acronym = acronym.unwrap_or_else(|| GUILD_ACRONYM_FALLBACK.to_owned());
        let scale = format!("{:.4}", get_fitted_guild_acronym_font_scale(&acronym));
        (acronym, scale)
    });
    jsx! {
        <span
            className={cx![styles::acronym, class_name]}
            style={style! { "--guild-acronym-font-scale" => scale }}
            data-flx={rest.text("data-flx").unwrap_or("guild.guild-acronym.acronym".into())}
        >
            <span className={styles::text} data-flx="guild.guild-acronym.text">{acronym}</span>
        </span>
    }
}
