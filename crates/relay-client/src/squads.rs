//! Squads: named whisper groups on top of the existing private whisper (F8).
//!
//! A squad is a saved list of people in one community, kept on this PC only.
//! Choosing a squad points the existing whisper at the squad members who are
//! in voice right now; holding F8 then talks only to them, exactly like
//! whispering to one person. Nothing new is sent to the server: the server
//! still checks each recipient, and members who are not in voice are named as
//! not reachable instead of being silently dropped.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const MAX_SQUADS: usize = 8;
pub(crate) const MAX_MEMBERS: usize = 16;
pub(crate) const MAX_NAME: usize = 32;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Squad {
    pub name: String,
    /// User ids in this community.
    pub members: BTreeSet<String>,
}

/// Squads per community scope (the same scope that keeps per-person volume).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Squads {
    #[serde(default)]
    scopes: BTreeMap<String, Vec<Squad>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SquadError {
    EmptyName,
    NameTooLong,
    NameTaken,
    TooManySquads,
    TooManyMembers,
    Missing,
}

impl SquadError {
    pub(crate) fn text(&self) -> &'static str {
        match self {
            Self::EmptyName => "Give the squad a name.",
            Self::NameTooLong => "Use a name of 32 characters or fewer.",
            Self::NameTaken => "A squad with that name already exists here.",
            Self::TooManySquads => "This community already has 8 squads. Delete one first.",
            Self::TooManyMembers => "A squad can have up to 16 people.",
            Self::Missing => "That squad no longer exists.",
        }
    }
}

fn clean_name(name: &str) -> Result<String, SquadError> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        Err(SquadError::EmptyName)
    } else if name.chars().count() > MAX_NAME {
        Err(SquadError::NameTooLong)
    } else {
        Ok(name)
    }
}

impl Squads {
    pub(crate) fn list(&self, scope: &str) -> &[Squad] {
        self.scopes.get(scope).map_or(&[], Vec::as_slice)
    }

    fn find_mut(&mut self, scope: &str, name: &str) -> Result<&mut Squad, SquadError> {
        self.scopes
            .get_mut(scope)
            .and_then(|list| list.iter_mut().find(|s| s.name == name))
            .ok_or(SquadError::Missing)
    }

    fn taken(&self, scope: &str, name: &str, except: Option<&str>) -> bool {
        self.list(scope)
            .iter()
            .any(|s| Some(s.name.as_str()) != except && s.name.to_lowercase() == name.to_lowercase())
    }

    pub(crate) fn create(&mut self, scope: &str, name: &str) -> Result<String, SquadError> {
        let name = clean_name(name)?;
        if self.taken(scope, &name, None) {
            return Err(SquadError::NameTaken);
        }
        let list = self.scopes.entry(scope.to_owned()).or_default();
        if list.len() >= MAX_SQUADS {
            return Err(SquadError::TooManySquads);
        }
        list.push(Squad { name: name.clone(), members: BTreeSet::new() });
        Ok(name)
    }

    pub(crate) fn rename(&mut self, scope: &str, from: &str, to: &str) -> Result<String, SquadError> {
        let to = clean_name(to)?;
        if self.taken(scope, &to, Some(from)) {
            return Err(SquadError::NameTaken);
        }
        self.find_mut(scope, from)?.name = to.clone();
        Ok(to)
    }

    pub(crate) fn delete(&mut self, scope: &str, name: &str) -> Result<(), SquadError> {
        let list = self.scopes.get_mut(scope).ok_or(SquadError::Missing)?;
        let before = list.len();
        list.retain(|s| s.name != name);
        if list.len() == before {
            return Err(SquadError::Missing);
        }
        if list.is_empty() {
            self.scopes.remove(scope);
        }
        Ok(())
    }

    pub(crate) fn add(&mut self, scope: &str, name: &str, user: &str) -> Result<(), SquadError> {
        let squad = self.find_mut(scope, name)?;
        if !squad.members.contains(user) && squad.members.len() >= MAX_MEMBERS {
            return Err(SquadError::TooManyMembers);
        }
        squad.members.insert(user.to_owned());
        Ok(())
    }

    pub(crate) fn remove(&mut self, scope: &str, name: &str, user: &str) -> Result<(), SquadError> {
        self.find_mut(scope, name)?.members.remove(user);
        Ok(())
    }

    /// The squad after `current` in this scope, wrapping around.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn next_after(&self, scope: &str, current: Option<&str>) -> Option<String> {
        let list = self.list(scope);
        let index = current
            .and_then(|name| list.iter().position(|s| s.name == name))
            .map_or(0, |i| (i + 1) % list.len().max(1));
        list.get(index).map(|s| s.name.clone())
    }
}

/// Who a whisper to this squad reaches right now.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reach {
    /// Members in voice in this community, other than you.
    pub reachable: Vec<String>,
    /// Members not in voice: a whisper does not reach them.
    pub absent: Vec<String>,
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn reach(squad: &Squad, in_voice: &BTreeSet<String>, me: &str) -> Reach {
    let mut result = Reach::default();
    for member in squad.members.iter().filter(|m| m.as_str() != me) {
        if in_voice.contains(member) {
            result.reachable.push(member.clone());
        } else {
            result.absent.push(member.clone());
        }
    }
    result
}

/// What the squad bar says. Counts only what the voice list shows.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn reach_text(name: &str, reach: &Reach) -> String {
    let total = reach.reachable.len() + reach.absent.len();
    match (reach.reachable.len(), total) {
        (_, 0) => format!("{name}: no members yet"),
        (0, _) => format!("{name}: nobody is in voice"),
        (1, 1) => format!("{name}: 1 in voice"),
        (n, t) if n == t => format!("{name}: all {t} in voice"),
        (n, t) => format!("{name}: {n} of {t} in voice"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = "https://a.example";

    fn ids(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn names_are_cleaned_unique_per_community_and_bounded() {
        let mut squads = Squads::default();
        assert_eq!(squads.create(HERE, "  Alpha   team "), Ok("Alpha team".into()));
        assert_eq!(squads.create(HERE, "alpha TEAM"), Err(SquadError::NameTaken));
        assert_eq!(squads.create("https://b.example", "Alpha team"), Ok("Alpha team".into()));
        assert_eq!(squads.create(HERE, "   "), Err(SquadError::EmptyName));
        assert_eq!(squads.create(HERE, &"x".repeat(33)), Err(SquadError::NameTooLong));
        for i in 1..MAX_SQUADS {
            squads.create(HERE, &format!("S{i}")).unwrap();
        }
        assert_eq!(squads.create(HERE, "One more"), Err(SquadError::TooManySquads));
        assert_eq!(squads.rename(HERE, "S1", "s2"), Err(SquadError::NameTaken));
        assert_eq!(squads.rename(HERE, "S1", "S1 renamed"), Ok("S1 renamed".into()));
        assert_eq!(squads.rename(HERE, "S1", "x"), Err(SquadError::Missing));
        squads.delete(HERE, "S1 renamed").unwrap();
        assert_eq!(squads.delete(HERE, "S1 renamed"), Err(SquadError::Missing));
    }

    #[test]
    fn members_are_bounded_and_adding_twice_is_harmless() {
        let mut squads = Squads::default();
        squads.create(HERE, "Raid").unwrap();
        for i in 0..MAX_MEMBERS {
            squads.add(HERE, "Raid", &format!("u{i}")).unwrap();
        }
        assert_eq!(squads.add(HERE, "Raid", "u0"), Ok(()));
        assert_eq!(squads.add(HERE, "Raid", "extra"), Err(SquadError::TooManyMembers));
        squads.remove(HERE, "Raid", "u0").unwrap();
        assert_eq!(squads.add(HERE, "Raid", "extra"), Ok(()));
        assert_eq!(squads.add(HERE, "Nope", "u1"), Err(SquadError::Missing));
    }

    #[test]
    fn a_whisper_reaches_only_members_in_voice_and_never_yourself() {
        let squad = Squad { name: "Raid".into(), members: ids(&["me", "mia", "noor", "kai"]) };
        let result = reach(&squad, &ids(&["me", "mia", "kai", "stranger"]), "me");
        assert_eq!(result.reachable, vec!["kai".to_owned(), "mia".to_owned()]);
        assert_eq!(result.absent, vec!["noor".to_owned()]);
        assert_eq!(reach_text("Raid", &result), "Raid: 2 of 3 in voice");
        let all = reach(&squad, &ids(&["mia", "noor", "kai"]), "me");
        assert_eq!(reach_text("Raid", &all), "Raid: all 3 in voice");
        let none = reach(&squad, &ids(&[]), "me");
        assert_eq!(reach_text("Raid", &none), "Raid: nobody is in voice");
        let one = reach(&Squad { name: "Duo".into(), members: ids(&["me", "mia"]) }, &ids(&["mia"]), "me");
        assert_eq!(reach_text("Duo", &one), "Duo: 1 in voice");
        let empty = reach(&Squad { name: "New".into(), members: ids(&["me"]) }, &ids(&["me"]), "me");
        assert_eq!(reach_text("New", &empty), "New: no members yet");
    }

    #[test]
    fn next_squad_cycles_in_order_and_starts_at_the_first() {
        let mut squads = Squads::default();
        assert_eq!(squads.next_after(HERE, None), None);
        for name in ["A", "B", "C"] {
            squads.create(HERE, name).unwrap();
        }
        assert_eq!(squads.next_after(HERE, None).as_deref(), Some("A"));
        assert_eq!(squads.next_after(HERE, Some("A")).as_deref(), Some("B"));
        assert_eq!(squads.next_after(HERE, Some("C")).as_deref(), Some("A"));
        assert_eq!(squads.next_after(HERE, Some("gone")).as_deref(), Some("A"));
    }

    #[test]
    fn squads_round_trip_through_preferences_and_old_files_load_empty() {
        let mut squads = Squads::default();
        squads.create(HERE, "Raid").unwrap();
        squads.add(HERE, "Raid", "mia").unwrap();
        let text = serde_json::to_string(&squads).unwrap();
        assert_eq!(serde_json::from_str::<Squads>(&text).unwrap(), squads);
        assert_eq!(serde_json::from_str::<Squads>("{}").unwrap(), Squads::default());
    }
}
