// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/ChannelConstants.ts, ThreadPermissionUtils.ts, GuildVisitConstants.ts,
// fluxer_app/src/features/permissions/utils/PermissionUtils.ts and relay/guild_admin/RelayGuildAdmin.ts

//! Permissions: the bits, and what somebody may do in a community or channel.

use crate::Id;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not, Sub, SubAssign};

/// A set of permissions. On the wire it is a decimal number in a text.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Permissions(pub u64);

macro_rules! bits {
    ($($name:ident = $bit:literal,)*) => {
        impl Permissions {
            $(pub const $name: Permissions = Permissions(1 << $bit);)*
            /// Every single permission with its name in the source, for the settings of bots.
            pub const NAMED: &'static [(&'static str, Permissions)] = &[$((stringify!($name), Permissions::$name),)*];
        }
    };
}
bits! {
    CREATE_INSTANT_INVITE = 0,
    KICK_MEMBERS = 1,
    BAN_MEMBERS = 2,
    ADMINISTRATOR = 3,
    MANAGE_CHANNELS = 4,
    MANAGE_GUILD = 5,
    ADD_REACTIONS = 6,
    VIEW_AUDIT_LOG = 7,
    PRIORITY_SPEAKER = 8,
    STREAM = 9,
    VIEW_CHANNEL = 10,
    SEND_MESSAGES = 11,
    SEND_TTS_MESSAGES = 12,
    MANAGE_MESSAGES = 13,
    EMBED_LINKS = 14,
    ATTACH_FILES = 15,
    READ_MESSAGE_HISTORY = 16,
    MENTION_EVERYONE = 17,
    USE_EXTERNAL_EMOJIS = 18,
    CONNECT = 20,
    SPEAK = 21,
    MUTE_MEMBERS = 22,
    DEAFEN_MEMBERS = 23,
    MOVE_MEMBERS = 24,
    USE_VAD = 25,
    CHANGE_NICKNAME = 26,
    MANAGE_NICKNAMES = 27,
    MANAGE_ROLES = 28,
    MANAGE_WEBHOOKS = 29,
    MANAGE_EXPRESSIONS = 30,
    REQUEST_TO_SPEAK = 32,
    USE_EXTERNAL_STICKERS = 37,
    MODERATE_MEMBERS = 40,
    CREATE_EXPRESSIONS = 43,
    SEND_POLLS = 49,
    PIN_MESSAGES = 51,
    BYPASS_SLOWMODE = 52,
    UPDATE_RTC_REGION = 53,
    VIEW_CHANNEL_MEMBERS = 54,
    MODERATE_STAGE = 55,
    SEE_VOTES_ON_ANONYMOUS_POLLS = 56,
    MANAGE_THREADS = 34,
    CREATE_PUBLIC_THREADS = 35,
    CREATE_PRIVATE_THREADS = 36,
    SEND_MESSAGES_IN_THREADS = 38,
}

impl Permissions {
    pub const NONE: Self = Self(0);
    pub const ALL: Self = {
        let (mut all, mut i) = (0, 0);
        while i < Self::NAMED.len() {
            all |= Self::NAMED[i].1 .0;
            i += 1;
        }
        Self(all)
    };
    pub const THREADS: Self = Self::of(&[
        Self::MANAGE_THREADS,
        Self::CREATE_PUBLIC_THREADS,
        Self::CREATE_PRIVATE_THREADS,
        Self::SEND_MESSAGES_IN_THREADS,
    ]);
    /// What a community's `@everyone` may do when it has no such role.
    pub const DEFAULT: Self = Self::of(&[
        Self::CREATE_INSTANT_INVITE,
        Self::ADD_REACTIONS,
        Self::STREAM,
        Self::VIEW_CHANNEL,
        Self::SEND_MESSAGES,
        Self::EMBED_LINKS,
        Self::ATTACH_FILES,
        Self::READ_MESSAGE_HISTORY,
        Self::USE_EXTERNAL_EMOJIS,
        Self::CONNECT,
        Self::SPEAK,
        Self::USE_VAD,
        Self::REQUEST_TO_SPEAK,
        Self::CHANGE_NICKNAME,
        Self::USE_EXTERNAL_STICKERS,
        Self::SEND_POLLS,
        Self::VIEW_CHANNEL_MEMBERS,
    ]);
    /// Lost without a second factor, in communities that ask for one.
    pub const ELEVATED: Self = Self::of(&[
        Self::KICK_MEMBERS,
        Self::BAN_MEMBERS,
        Self::ADMINISTRATOR,
        Self::MANAGE_CHANNELS,
        Self::MANAGE_GUILD,
        Self::MANAGE_ROLES,
        Self::MANAGE_MESSAGES,
        Self::MANAGE_WEBHOOKS,
        Self::MANAGE_EXPRESSIONS,
        Self::MODERATE_MEMBERS,
        Self::SEE_VOTES_ON_ANONYMOUS_POLLS,
        Self::MANAGE_THREADS,
    ]);
    /// The most a visitor who has not joined can have.
    pub const VISITOR: Self = Self::of(&[Self::VIEW_CHANNEL, Self::READ_MESSAGE_HISTORY]);
    /// What an administrator can do in a Relay community without webhooks and link previews.
    pub const RELAY_ALL: Self = Self::of(&[
        Self::VIEW_CHANNEL,
        Self::READ_MESSAGE_HISTORY,
        Self::VIEW_CHANNEL_MEMBERS,
        Self::SEND_MESSAGES,
        Self::ADD_REACTIONS,
        Self::ATTACH_FILES,
        Self::SEND_POLLS,
        Self::CREATE_PUBLIC_THREADS,
        Self::SEND_MESSAGES_IN_THREADS,
        Self::MANAGE_THREADS,
        Self::CONNECT,
        Self::SPEAK,
        Self::USE_VAD,
        Self::REQUEST_TO_SPEAK,
        Self::STREAM,
        Self::MANAGE_CHANNELS,
        Self::MANAGE_EXPRESSIONS,
        Self::CREATE_EXPRESSIONS,
        Self::MANAGE_MESSAGES,
        Self::PIN_MESSAGES,
        Self::BYPASS_SLOWMODE,
        Self::KICK_MEMBERS,
        Self::BAN_MEMBERS,
        Self::MODERATE_MEMBERS,
        Self::VIEW_AUDIT_LOG,
        Self::CREATE_INSTANT_INVITE,
        Self::MANAGE_ROLES,
        Self::ADMINISTRATOR,
        Self::MANAGE_GUILD,
    ]);

    pub const fn of(list: &[Self]) -> Self {
        let (mut all, mut i) = (0, 0);
        while i < list.len() {
            all |= list[i].0;
            i += 1;
        }
        Self(all)
    }

    /// Has all of these.
    pub const fn has(self, asked: Self) -> bool {
        self.0 & asked.0 == asked.0
    }

    /// Has at least one of these.
    pub const fn has_any(self, asked: Self) -> bool {
        self.0 & asked.0 != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn parse(text: &str) -> Option<Self> {
        text.parse().ok().map(Self)
    }
}

impl BitOr for Permissions {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
impl BitAnd for Permissions {
    type Output = Self;
    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}
/// Without these: `a & ~b` of the source.
impl Sub for Permissions {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}
impl Not for Permissions {
    type Output = Self;
    fn not(self) -> Self {
        Self(!self.0)
    }
}
impl BitOrAssign for Permissions {
    fn bitor_assign(&mut self, other: Self) {
        *self = *self | other;
    }
}
impl BitAndAssign for Permissions {
    fn bitand_assign(&mut self, other: Self) {
        *self = *self & other;
    }
}
impl SubAssign for Permissions {
    fn sub_assign(&mut self, other: Self) {
        *self = *self - other;
    }
}
impl fmt::Display for Permissions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
impl fmt::Debug for Permissions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<_> = Self::NAMED.iter().filter(|(_, bit)| self.has(*bit)).map(|(name, _)| *name).collect();
        write!(f, "{}[{}]", self.0, names.join("|"))
    }
}
impl Serialize for Permissions {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Permissions {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        crate::id::number_or_text(from, "permissions").map(Self)
    }
}

/// One rule of a channel, for a role or a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overwrite {
    pub id: Id,
    /// 0 for a role, 1 for a person.
    #[serde(rename = "type", default)]
    pub kind: u8,
    #[serde(default)]
    pub allow: Permissions,
    #[serde(default)]
    pub deny: Permissions,
}

/// The features a Relay community carries, as far as they change permissions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelayFeatures {
    /// It is a Relay community (`RELAY_ENCRYPTED` or `RELAY_OPEN`).
    pub relay: bool,
    pub webhooks: bool,
    pub link_previews: bool,
}
impl RelayFeatures {
    pub fn read<'a>(features: impl IntoIterator<Item = &'a str>) -> Self {
        let mut found = Self::default();
        for feature in features {
            match feature {
                "RELAY_ENCRYPTED" | "RELAY_OPEN" => found.relay = true,
                "RELAY_WEBHOOKS" => found.webhooks = true,
                "RELAY_LINK_PREVIEWS" => found.link_previews = true,
                _ => {}
            }
        }
        found
    }

    /// What `ADMINISTRATOR` stands for.
    pub fn administrator(self) -> Permissions {
        if !self.relay {
            return Permissions::ALL;
        }
        let mut all = Permissions::RELAY_ALL;
        if self.webhooks {
            all |= Permissions::MANAGE_WEBHOOKS;
        }
        if self.link_previews {
            all |= Permissions::EMBED_LINKS;
        }
        all
    }
}

/// Everything [`compute`] looks at. The stores fill it in.
pub struct Inputs<'a> {
    pub user: Id,
    pub guild: Id,
    pub owner: Id,
    /// What a role of the community may do; `@everyone` has the id of the community.
    pub role: &'a dyn Fn(Id) -> Option<Permissions>,
    /// The person's roles; `None` when the member is not known here.
    pub member_roles: Option<&'a [Id]>,
    /// The channel's rules; empty for the community itself.
    pub overwrites: &'a [Overwrite],
    pub features: RelayFeatures,
    /// It is about the present user, who only visits this community.
    pub visiting: bool,
    /// The community asks for a second factor (`mfa_level` 1), and this is the present user, who has none.
    pub lacks_second_factor: bool,
}

/// `computePermissions` of the source.
pub fn compute(on: &Inputs) -> Permissions {
    // As in an object made of the list, the last rule for an id counts.
    let rule = |id: Id| on.overwrites.iter().rev().find(|rule| rule.id == id);
    let everyone = (on.role)(on.guild).unwrap_or(Permissions::DEFAULT);
    if on.visiting {
        let mut may = everyone - Permissions::ADMINISTRATOR;
        if let Some(rule) = rule(on.guild) {
            may = may - rule.deny | rule.allow;
        }
        return may & Permissions::VISITOR;
    }
    if on.owner == on.user {
        return Permissions::ALL;
    }
    let roles = on.member_roles.unwrap_or(&[]);
    let mut may = roles.iter().filter_map(|role| (on.role)(*role)).fold(everyone, |all, role| all | role);
    if may.has(Permissions::ADMINISTRATOR) {
        may = on.features.administrator();
    } else {
        if let Some(rule) = rule(on.guild) {
            may = may - rule.deny | rule.allow;
        }
        if on.member_roles.is_some() {
            let (mut allow, mut deny) = (Permissions::NONE, Permissions::NONE);
            for rule in roles.iter().filter_map(|role| rule(*role)) {
                allow |= rule.allow;
                deny |= rule.deny;
            }
            may = may - deny | allow;
            if let Some(rule) = rule(on.user) {
                may = may - rule.deny | rule.allow;
            }
        }
    }
    if on.lacks_second_factor {
        may -= Permissions::ELEVATED;
    }
    may
}

/// As much of a role as its rank needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rank {
    pub id: Id,
    pub position: i64,
}
impl Rank {
    /// `a` stands above `b`; of two at the same height, the older one.
    pub fn is_above(self, other: Rank) -> bool {
        if self.position != other.position {
            self.position > other.position
        } else {
            self.id < other.id
        }
    }

    pub fn highest(of: impl IntoIterator<Item = Rank>) -> Option<Rank> {
        of.into_iter().reduce(|best, next| if next.is_above(best) { next } else { best })
    }
}

/// `isRoleHigher`: may somebody with `mine` act on somebody or something with `theirs`?
pub fn is_role_higher(is_owner: bool, mine: Option<Rank>, theirs: Option<Rank>) -> bool {
    match (mine, theirs) {
        _ if is_owner => true,
        (None, _) => false,
        (Some(_), None) => true,
        (Some(mine), Some(theirs)) => mine.is_above(theirs),
    }
}

/// What a person may do in a thread, from what they may do in its channel.
pub fn thread_view(parent: Permissions) -> Permissions {
    let may = with_implicit_thread_bits(parent);
    if may.has(Permissions::SEND_MESSAGES_IN_THREADS) {
        may | Permissions::SEND_MESSAGES
    } else {
        may - Permissions::SEND_MESSAGES
    }
}

pub fn with_implicit_thread_bits(may: Permissions) -> Permissions {
    if may.has(Permissions::ADMINISTRATOR) {
        may | Permissions::ALL
    } else {
        may
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUILD: Id = Id(100);
    const ROLE: Id = Id(5);
    const ME: Id = Id(1);

    fn may(everyone: Permissions, role: Permissions, rules: &[Overwrite], change: impl Fn(&mut Inputs)) -> Permissions {
        let role = move |id| (id == GUILD).then_some(everyone).or((id == ROLE).then_some(role));
        let mut inputs = Inputs {
            user: ME,
            guild: GUILD,
            owner: Id(2),
            role: &role,
            member_roles: Some(&[ROLE]),
            overwrites: rules,
            features: RelayFeatures::default(),
            visiting: false,
            lacks_second_factor: false,
        };
        change(&mut inputs);
        compute(&inputs)
    }
    fn rule(id: Id, allow: Permissions, deny: Permissions) -> Overwrite {
        Overwrite { id, kind: 0, allow, deny }
    }

    #[test]
    fn the_numbers_of_the_source() {
        use crate::constants::{channel_constants, thread_permission_utils};
        assert_eq!(Permissions::DEFAULT.0, channel_constants::DEFAULT_PERMISSIONS);
        assert_eq!(Permissions::ALL.0, thread_permission_utils::THREAD_AWARE_ALL_PERMISSIONS);
        assert_eq!((Permissions::ELEVATED - Permissions::MANAGE_THREADS).0, channel_constants::ELEVATED_PERMISSIONS);
        for (name, bit) in channel_constants::permissions::ENTRIES.iter().chain(thread_permission_utils::thread_permission_flags::ENTRIES) {
            assert!(Permissions::NAMED.contains(&(name, Permissions(*bit))), "{name}");
        }
    }

    #[test]
    fn rules_apply_in_order() {
        let (view, send) = (Permissions::VIEW_CHANNEL, Permissions::SEND_MESSAGES);
        let none = Permissions::NONE;
        assert_eq!(may(view, send, &[], |_| ()), view | send);
        assert_eq!(may(view, send, &[rule(GUILD, none, view)], |_| ()), send);
        // A role's yes beats everyone's no, the person's own rule beats both.
        assert_eq!(may(view, send, &[rule(ROLE, view, none), rule(GUILD, none, view)], |_| ()), view | send);
        assert_eq!(may(view, send, &[rule(ROLE, view, none), rule(ME, none, view)], |_| ()), send);
        // Not a known member: only what everyone may.
        assert_eq!(may(view, send, &[rule(ME, send, none)], |on| on.member_roles = None), view);
        assert_eq!(may(none, none, &[], |on| on.owner = ME), Permissions::ALL);
    }

    #[test]
    fn administrators_visitors_and_second_factor() {
        let (view, admin) = (Permissions::VIEW_CHANNEL, Permissions::ADMINISTRATOR);
        assert_eq!(may(view, admin, &[rule(ME, Permissions::NONE, view)], |_| ()), Permissions::ALL);
        let relay = RelayFeatures::read(["RELAY_OPEN", "RELAY_WEBHOOKS"]);
        let all = may(view, admin, &[], |on| on.features = relay);
        assert!(all.has(Permissions::MANAGE_WEBHOOKS) && !all.has_any(Permissions::EMBED_LINKS | Permissions::SPEAK - Permissions::SPEAK));
        assert_eq!(may(Permissions::DEFAULT, admin, &[], |on| on.visiting = true), Permissions::VISITOR);
        assert_eq!(may(view, Permissions::KICK_MEMBERS, &[], |on| on.lacks_second_factor = true), view);
    }

    #[test]
    fn ranks() {
        let rank = |id, position| Some(Rank { id: Id(id), position });
        assert!(is_role_higher(false, rank(9, 2), rank(1, 1)));
        assert!(is_role_higher(false, rank(1, 1), rank(2, 1)));
        assert!(!is_role_higher(false, None, None) && is_role_higher(true, None, rank(1, 1)));
        assert_eq!(Rank::highest([rank(3, 1), rank(2, 1), rank(8, 0)].into_iter().flatten()), rank(2, 1));
    }

    #[test]
    fn on_the_wire() {
        assert_eq!(serde_json::to_string(&Permissions::DEFAULT).unwrap(), "\"18577490301013569\"");
        assert_eq!(serde_json::from_str::<Permissions>("\"1024\"").unwrap(), Permissions::VIEW_CHANNEL);
        assert_eq!(serde_json::from_str::<Permissions>("1024").unwrap(), Permissions::VIEW_CHANNEL);
    }
}
