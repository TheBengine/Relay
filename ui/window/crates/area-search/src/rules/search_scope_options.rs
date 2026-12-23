// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/SearchScopeOptions.ts, SearchScopeResolution.ts and the scope
// icons of message_search_bar/MessageSearchBarUtils.ts

use super::search_utils::Scope;
use base::{tr, Str};
use icons::IconRef;
use state::Channel;

/// The first one is the default. `None`: no channel, so a community's.
pub fn get_scope_options(channel: Option<&Channel>) -> Vec<(Scope, Str)> {
    let is_dm = channel.is_some_and(|channel| channel.is_dm() || channel.is_group_dm() || channel.is_personal_notes());
    if is_dm {
        return vec![
            (Scope::Current, tr!("Current DM")),
            (Scope::AllDms, tr!("All DMs")),
            (Scope::OpenDms, tr!("Open DMs")),
            (Scope::All, tr!("All DMs + communities")),
            (Scope::OpenDmsAndAllGuilds, tr!("Open DMs + communities")),
        ];
    }
    vec![
        (Scope::Current, tr!("Current community")),
        (Scope::AllGuilds, tr!("All communities")),
        (Scope::AllDms, tr!("All DMs only")),
        (Scope::OpenDms, tr!("Open DMs only")),
        (Scope::All, tr!("All DMs + communities")),
        (Scope::OpenDmsAndAllGuilds, tr!("Open DMs + communities")),
    ]
}

pub fn scope_icon(scope: Scope) -> IconRef {
    match scope {
        Scope::Current => icons::TextChannelIcon::ICON,
        Scope::AllDms => icons::ChatCircleIcon::ICON,
        Scope::OpenDms => icons::ChatCenteredDotsIcon::ICON,
        Scope::AllGuilds => icons::GlobeIcon::ICON,
        Scope::All | Scope::OpenDmsAndAllGuilds => icons::UsersIcon::ICON,
    }
}

/// What was picked goes before what the query says, and that before what was picked last.
pub fn resolve_search_scope(active: Scope, parsed: Option<Scope>, wanted: Option<Scope>, options: &[(Scope, Str)]) -> Scope {
    let offered = |scope: &Scope| options.iter().any(|(one, _)| one == scope);
    let wanted = if wanted.is_some() { wanted } else { parsed };
    wanted.filter(offered).or(Some(active).filter(offered)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_that_are_not_offered_do_not_count() {
        let options = [(Scope::Current, Str::default()), (Scope::AllGuilds, Str::default())];
        assert_eq!(resolve_search_scope(Scope::Current, Some(Scope::AllGuilds), None, &options), Scope::AllGuilds);
        assert_eq!(resolve_search_scope(Scope::AllGuilds, None, Some(Scope::AllDms), &options), Scope::AllGuilds);
        assert_eq!(resolve_search_scope(Scope::AllDms, None, None, &options), Scope::Current);
    }
}
