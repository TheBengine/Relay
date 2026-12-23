// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/models/User.ts and utils/UserTagUtils.ts

use crate::app::limit_resolver_adapter::{resolve_limit, LimitContext};
use crate::app::runtime_config::runtime_config;
use base::constants::account_identity_constants::account_identity_modes;
use base::constants::account_tier_constants::{account_tiers, account_verification_needs};
use base::constants::admin_ac_ls::admin_ac_ls;
use base::constants::user_constants::{public_user_flags, user_authenticator_types};
use base::constants::user_trait_constants::user_traits;
use base::wire::{self, Field, When};
use base::{Id, Str};
use std::rc::Rc;

/// The keys that a user may come without: absent, `null` and a value differ here.
macro_rules! optional_keys {
    ($do:ident) => {
        $do! {
            is_staff: bool, acls: Vec<Str>, email: Str, email_bounced: bool, account_limited: bool, bio: Str, banner: Str,
            banner_color: u32, pronouns: Str, accent_color: u32, timezone: Str, timezone_privacy_flags: u32, mfa_enabled: bool,
            authenticator_types: Vec<u32>, verified: bool, premium_type: u32, premium_since: When, premium_until: When,
            hidden_profile_badges: Vec<Str>, password_last_changed_at: When, last_voice_activity_sharing_change_at: When,
            nsfw_allowed: bool, mature_content_unlocked: bool, terms_agreed_at: When, privacy_agreed_at: When, claimed: bool,
            account_tier: Str, verification_need: Str, has_password: bool, date_of_birth_required: bool,
            date_of_birth_skippable: bool, has_age_range: bool,
        }
    };
}

macro_rules! define {
    ($($key:ident: $ty:ty,)*) => {
        /// A person, as far as this window has heard of them. Premium's own settings are left out.
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct User {
            pub id: Id,
            pub username: Str,
            pub discriminator: Str,
            pub global_name: Option<Str>,
            pub avatar: Option<Str>,
            pub avatar_color: Option<u32>,
            pub bot: bool,
            pub system: bool,
            pub flags: u64,
            /// Whether they want a mention with replies.
            pub mention_flags: u32,
            pub traits: Vec<Str>,
            $(pub $key: Field<$ty>,)*
        }

        impl User {
            pub fn new(user: &wire::User) -> Self {
                Self {
                    id: user.id,
                    username: user.username.or(Str::EMPTY),
                    discriminator: user.discriminator.or(Str::EMPTY),
                    global_name: user.global_name.cloned(),
                    avatar: user.avatar.cloned(),
                    avatar_color: user.avatar_color.cloned(),
                    bot: user.bot.or(false),
                    system: user.system.or(false),
                    flags: user.flags.or(0),
                    mention_flags: user.mention_flags.or(0),
                    traits: user.traits.value().map(|traits| tidy(traits)).unwrap_or_default(),
                    $($key: user.$key.clone(),)*
                }
            }

            /// `clear_missing`: what `updates` does not name is forgotten, except for name, picture and flags.
            pub fn with_updates(&self, updates: &wire::User, clear_missing: bool) -> Self {
                Self {
                    id: self.id,
                    username: updates.username.or(self.username.clone()),
                    discriminator: updates.discriminator.or(self.discriminator.clone()),
                    global_name: updates.global_name.over(self.global_name.clone()),
                    avatar: updates.avatar.over(self.avatar.clone()),
                    avatar_color: updates.avatar_color.over(self.avatar_color),
                    bot: updates.bot.or(self.bot),
                    system: updates.system.or(self.system),
                    flags: updates.flags.or(self.flags),
                    mention_flags: updates.mention_flags.over(Some(self.mention_flags)).unwrap_or(0),
                    traits: match updates.traits.value().map(|traits| tidy(traits)) {
                        Some(traits) if !traits.is_empty() || clear_missing => traits,
                        None if clear_missing && updates.traits.is_absent() => Vec::new(),
                        _ => self.traits.clone(),
                    },
                    $($key: match &updates.$key {
                        Field::Absent if clear_missing => Field::Absent,
                        Field::Absent => self.$key.clone(),
                        known => known.clone(),
                    },)*
                }
            }

            /// `toJSON` of the source.
            pub fn to_wire(&self) -> wire::User {
                wire::User {
                    id: self.id,
                    username: Field::Is(self.username.clone()),
                    discriminator: Field::Is(self.discriminator.clone()),
                    global_name: self.global_name.clone().into(),
                    avatar: self.avatar.clone().into(),
                    avatar_color: self.avatar_color.into(),
                    bot: Field::Is(self.bot),
                    system: Field::Is(self.system),
                    flags: Field::Is(self.flags),
                    mention_flags: if self.mention_flags == 0 { Field::Absent } else { Field::Is(self.mention_flags) },
                    traits: if self.traits.is_empty() { Field::Absent } else { Field::Is(self.traits.clone()) },
                    $($key: self.$key.clone(),)*
                    ..Default::default()
                }
            }
        }
    };
}
optional_keys!(define);

/// Without empty ones and repetitions.
fn tidy(list: &[Str]) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::with_capacity(list.len());
    for item in list {
        if !item.is_empty() && !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
}

impl User {
    /// The name to show where no community has its own.
    pub fn display_name(&self) -> Str {
        match &self.global_name {
            Some(name) if !name.is_empty() => name.clone(),
            _ => self.username.clone(),
        }
    }

    /// `name#1234`, or only the name where names are unique.
    pub fn tag(&self) -> Str {
        if self.shows_discriminator() {
            format!("{}#{}", self.username, self.discriminator).into()
        } else {
            self.username.clone()
        }
    }

    /// `shouldShowDiscriminator`
    pub fn shows_discriminator(&self) -> bool {
        let zeros = !self.discriminator.is_empty() && self.discriminator.bytes().all(|b| b == b'0');
        !runtime_config().uses_unique_usernames() || self.bot || !zeros
    }

    pub fn created_at(&self) -> f64 {
        self.id.timestamp()
    }

    pub fn is_account_limited(&self) -> bool {
        self.account_limited.or(false)
    }

    pub fn has_trait(&self, name: &str) -> bool {
        self.traits.iter().any(|known| known == name)
    }

    pub fn has_premium_entitlement(&self) -> bool {
        self.premium_type.or(0) > 0 || self.has_trait("premium")
    }

    pub fn is_premium(&self) -> bool {
        self.has_premium_entitlement()
    }

    pub fn is_staff(&self) -> bool {
        self.is_staff.or(self.flags & u64::from(public_user_flags::STAFF) != 0)
    }

    pub fn has_admin_acl(&self, acl: &str) -> bool {
        self.acls.value().is_some_and(|acls| acls.iter().any(|known| known == acl || known == admin_ac_ls::WILDCARD))
    }

    pub fn is_claimed(&self) -> bool {
        self.account_tier() != account_tiers::UNCLAIMED
    }

    pub fn reports_account_tier(&self) -> bool {
        self.account_tier.is_present() || self.claimed.is_present()
    }

    pub fn has_password(&self) -> bool {
        self.has_password.or(self.password_last_changed_at.value().is_some())
    }

    /// `localCredential` is not `none`.
    pub fn has_local_credential(&self) -> bool {
        let web_authn = |types: &Vec<u32>| types.contains(&user_authenticator_types::WEBAUTHN);
        self.has_password() || self.has_trait(user_traits::PASSKEY) || self.authenticator_types.value().is_some_and(web_authn)
    }

    /// `AccountTiers`: `unclaimed`, `unverified` or `verified`.
    pub fn account_tier(&self) -> Str {
        if let Some(tier) = self.account_tier.value() {
            return tier.clone();
        }
        let derived = self.derived_account_tier();
        Str::Static(match self.claimed.value() {
            None => derived,
            Some(false) => account_tiers::UNCLAIMED,
            Some(true) if derived == account_tiers::UNCLAIMED => account_tiers::VERIFIED,
            Some(true) => derived,
        })
    }

    /// `resolveAccountTier`
    fn derived_account_tier(&self) -> &'static str {
        let config = runtime_config();
        let by_credential = || if self.has_local_credential() { account_tiers::VERIFIED } else { account_tiers::UNCLAIMED };
        if self.bot || self.system || self.has_trait(user_traits::SSO) {
            account_tiers::VERIFIED
        } else if config.account_identity() == account_identity_modes::USERNAME {
            by_credential()
        } else if self.email.value().is_none() {
            account_tiers::UNCLAIMED
        } else if config.verifies_by_local_credential() {
            by_credential()
        } else if self.verified.or(false) {
            account_tiers::VERIFIED
        } else {
            account_tiers::UNVERIFIED
        }
    }

    /// `AccountVerificationNeeds`; `None` when nothing is asked.
    pub fn verification_need(&self) -> Option<Str> {
        let tier = self.account_tier();
        if self.verification_need.is_present() && self.account_tier.value() == Some(&tier) {
            return self.verification_need.cloned();
        }
        let by_name = runtime_config().account_identity() == account_identity_modes::USERNAME;
        match tier.as_str() {
            account_tiers::UNVERIFIED => Some(Str::Static(account_verification_needs::CONFIRM_EMAIL)),
            account_tiers::UNCLAIMED if by_name || self.email.value().is_some() => {
                Some(Str::Static(account_verification_needs::SET_PASSWORD))
            }
            account_tiers::UNCLAIMED => Some(Str::Static(account_verification_needs::ADD_EMAIL)),
            _ => None,
        }
    }

    /// A limit of this server for this person, or `fallback` while the server's limits are unknown.
    pub fn limit(&self, key: &'static str, fallback: f64) -> f64 {
        resolve_limit(key, fallback, &LimitContext { traits: self.traits.clone(), guild_features: Vec::new() })
    }

    pub fn same(&self, other: &Rc<User>) -> bool {
        self == &**other
    }
}

macro_rules! limits {
    ($($name:ident = $key:literal;)*) => {
        impl User {
            $(pub fn $name(&self) -> f64 {
                self.limit($key, crate::app::limit_resolver_adapter::stock_limit($key))
            })*
        }
    };
}
limits! {
    max_guilds = "max_guilds";
    max_message_length = "max_message_length";
    max_attachment_file_size = "max_attachment_file_size";
    max_attachments_per_message = "max_attachments_per_message";
    max_bio_length = "max_bio_length";
    max_bookmarks = "max_bookmarks";
    max_favorite_memes = "max_favorite_memes";
    max_favorite_meme_tags = "max_favorite_meme_tags";
    guild_visit_history_days = "guild_visit_history_days_unverified";
    max_group_dm_recipients = "max_group_dm_recipients";
}
