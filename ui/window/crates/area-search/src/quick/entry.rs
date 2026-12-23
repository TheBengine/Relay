// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/QuickSwitcherTypes.ts, QuickSwitcherResultConverters.ts and
// QuickSwitcherSelection.ts

use base::{Id, Str};
use state::user::settings_utils::settings_constants::SettingsTab;
use state::{Channel, Guild, User};
use std::rc::Rc;

/// Where a result leads. A header leads nowhere.
#[derive(Clone)]
pub enum Target {
    Header,
    /// With the direct message, if there is one already.
    User(Rc<User>, Option<Id>),
    GroupDm(Rc<Channel>),
    TextChannel(Rc<Channel>),
    VoiceChannel(Rc<Channel>),
    Guild(Rc<Guild>),
    Home,
    Favorites,
    /// With the section inside the tab.
    Settings(SettingsTab, Option<&'static str>),
    /// To a channel or a message, as a path.
    Link(Str),
    /// An address of the app itself.
    DeepLink(Str),
}

#[derive(Clone)]
pub struct Entry {
    pub id: Str,
    pub title: Str,
    pub subtitle: Option<Str>,
    pub target: Target,
}

impl Entry {
    pub fn new(id: impl Into<Str>, title: impl Into<Str>, subtitle: Option<Str>, target: Target) -> Self {
        Self { id: id.into(), title: title.into(), subtitle, target }
    }

    pub fn header(id: impl Into<Str>, title: Str) -> Self {
        Self::new(id, title, None, Target::Header)
    }

    pub fn is_header(&self) -> bool {
        matches!(self.target, Target::Header)
    }

    /// `getResultKey`
    pub fn key(&self) -> String {
        let kind = match self.target {
            Target::Header => "header",
            Target::User(..) => "user",
            Target::GroupDm(_) => "group_dm",
            Target::TextChannel(_) => "text_channel",
            Target::VoiceChannel(_) => "voice_channel",
            Target::Guild(_) => "guild",
            Target::Home | Target::Favorites => "virtual_guild",
            Target::Settings(..) => "settings",
            Target::Link(_) | Target::DeepLink(_) => "link",
        };
        format!("{kind}-{}", self.id)
    }

    /// The channel whose unread messages count.
    pub fn channel_id(&self) -> Option<Id> {
        match &self.target {
            Target::User(_, dm) => *dm,
            Target::GroupDm(channel) | Target::TextChannel(channel) | Target::VoiceChannel(channel) => Some(channel.id),
            _ => None,
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        self.key() == other.key() && self.title == other.title && self.subtitle == other.subtitle
    }
}

pub fn get_first_selectable_index(results: &[Entry]) -> Option<usize> {
    results.iter().position(|result| !result.is_header())
}

pub fn has_same_result_identity(previous: &[Entry], next: &[Entry]) -> bool {
    previous.len() == next.len() && previous.iter().zip(next).all(|(a, b)| a.is_same(b))
}

/// Up or down from here, past the headers and around the ends.
pub fn find_next_selectable_index(results: &[Entry], from: Option<usize>, down: bool) -> Option<usize> {
    let count = results.len();
    let mut index = from;
    for _ in 0..count {
        let next = match (index, down) {
            (None, true) => 0,
            (Some(index), true) => (index + 1) % count,
            (None | Some(0), false) => count - 1,
            (Some(index), false) => index - 1,
        };
        if !results.get(next).is_none_or(Entry::is_header) {
            return Some(next);
        }
        index = Some(next);
    }
    from
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_past_headers_and_around() {
        let entry = |id: &'static str| Entry::new(id, id, None, Target::Home);
        let results = [Entry::header("a", "A".into()), entry("b"), Entry::header("c", "C".into()), entry("d")];
        assert_eq!(get_first_selectable_index(&results), Some(1));
        let next = |from, down| find_next_selectable_index(&results, from, down);
        assert_eq!(next(Some(1), true), Some(3));
        assert_eq!(next(Some(3), true), Some(1));
        assert_eq!(next(Some(1), false), Some(3));
        assert_eq!(next(None, false), Some(3));
        assert_eq!(find_next_selectable_index(&results[..1], None, true), None);
    }
}
