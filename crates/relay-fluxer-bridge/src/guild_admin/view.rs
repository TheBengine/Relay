//! What this area reads about one community. The foundation's `World` will
//! hand these out; until then the wiring builds them from what it holds.
use crate::ids::Kind;
use crate::world::{Scope, OWN_USER_KEY};
use crate::Ids;
use relay_protocol::{Bootstrap, ChannelPermission, User};
use serde::Deserialize;
use std::collections::HashMap;

/// A row of `GET /api/categories`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Category {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub position: i64,
}

/// A row of `GET /api/members` (moderators and admins only).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct AdminMember {
    pub id: String,
    pub username: String,
    pub role: String,
    /// `active`, `banned` or `removed`.
    pub status: String,
    #[serde(default)]
    pub timeout_until_ms: Option<u64>,
}

/// One connected community, as this area sees it.
pub struct CommunityView<'a> {
    pub bootstrap: &'a Bootstrap,
    /// From `GET /api/categories`; empty until fetched.
    pub categories: &'a [Category],
    /// Channel rules by Relay channel id, for channels whose rules this
    /// account may read (`GET /api/channels/{id}/permissions`).
    pub channel_rules: &'a HashMap<String, Vec<ChannelPermission>>,
    /// `GET /api/members`, when this account moderates.
    pub admin_members: Option<&'a [AdminMember]>,
    /// The person's own `mention_flags` here ("Reply mention preference"),
    /// kept on this PC.
    pub reply_mention: u8,
    /// First-seen time for objects Relay keeps no creation time for.
    pub now_ms: u64,
}

impl CommunityView<'_> {
    pub fn server_id(&self) -> &str {
        &self.bootstrap.server_id
    }

    /// The foundation's id scope for this community: every key and id goes
    /// through it, so this area and the rest of the bridge agree.
    pub fn scope(&self) -> Scope<'_> {
        Scope {
            server_id: self.server_id(),
            own_user_id: &self.bootstrap.user.id,
            now_ms: self.now_ms,
        }
    }

    /// `<server id>/<relay id>`, the id map key for objects of this community.
    pub fn key(&self, relay_id: &str) -> String {
        self.scope().key(relay_id)
    }

    pub fn guild_id(&self, ids: &mut dyn Ids) -> String {
        self.scope().guild_id(ids)
    }

    pub fn user_id(&self, ids: &mut dyn Ids, relay_user: &str) -> String {
        self.scope().user_id(ids, relay_user)
    }

    /// The Relay user behind a snowflake the client sent.
    pub fn relay_user(&self, ids: &dyn Ids, snowflake: &str) -> Option<String> {
        let key = ids.relay_id(Kind::User, snowflake)?;
        if key == OWN_USER_KEY {
            return Some(self.bootstrap.user.id.clone());
        }
        self.strip(&key)
    }

    pub fn channel_id(&self, ids: &mut dyn Ids, relay_channel: &str) -> String {
        self.scope().channel_id(ids, relay_channel)
    }

    pub fn relay_channel(&self, ids: &dyn Ids, snowflake: &str) -> Option<String> {
        self.strip(&ids.relay_id(Kind::Channel, snowflake)?)
    }

    pub fn role_id(&self, ids: &mut dyn Ids, relay_role: &str) -> String {
        ids.snowflake(Kind::Role, &self.key(relay_role), self.now_ms)
    }

    /// Ids of the three roles every Relay community has built in.
    pub fn builtin(&self, ids: &mut dyn Ids) -> Builtin {
        Builtin {
            everyone: self.guild_id(ids),
            moderator: self.role_id(ids, BUILTIN_MODERATOR),
            admin: self.role_id(ids, BUILTIN_ADMIN),
        }
    }

    /// Which role a snowflake names: built-in or custom (Relay id).
    pub fn role(&self, ids: &mut dyn Ids, snowflake: &str) -> Option<RoleRef> {
        let builtin = self.builtin(ids);
        if snowflake == builtin.everyone {
            return Some(RoleRef::Everyone);
        }
        if snowflake == builtin.moderator {
            return Some(RoleRef::Moderator);
        }
        if snowflake == builtin.admin {
            return Some(RoleRef::Admin);
        }
        let id = self.strip(&ids.relay_id(Kind::Role, snowflake)?)?;
        self.bootstrap
            .roles
            .iter()
            .any(|role| role.id == id)
            .then_some(RoleRef::Custom(id))
    }

    pub fn member(&self, relay_user: &str) -> Option<&User> {
        self.bootstrap
            .members
            .iter()
            .find(|user| user.id == relay_user)
    }

    pub fn category(&self, relay_id: &str) -> Option<&Category> {
        self.categories
            .iter()
            .find(|category| category.id == relay_id)
    }

    /// The account may manage channels here (Relay's own check).
    pub fn has(&self, permission: u32) -> bool {
        let bits = self.bootstrap.permissions;
        bits & relay_protocol::PERMISSION_ADMIN != 0 || bits & permission == permission
    }

    fn strip(&self, key: &str) -> Option<String> {
        key.strip_prefix(self.server_id())?
            .strip_prefix('/')
            .map(str::to_owned)
    }
}

/// Relay id keys for the built-in roles. Not real Relay ids: the prefix
/// keeps them apart from role uuids.
pub const BUILTIN_MODERATOR: &str = "builtin:moderator";
pub const BUILTIN_ADMIN: &str = "builtin:admin";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Builtin {
    pub everyone: String,
    pub moderator: String,
    pub admin: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoleRef {
    /// Relay's built-in `member` role.
    Everyone,
    Moderator,
    Admin,
    Custom(String),
}

impl RoleRef {
    /// The `subject_id` Relay's channel rules use for this role.
    pub fn rule_subject(&self) -> &str {
        match self {
            RoleRef::Everyone => "member",
            RoleRef::Moderator => "moderator",
            RoleRef::Admin => "admin",
            RoleRef::Custom(id) => id,
        }
    }

    pub fn is_builtin(&self) -> bool {
        !matches!(self, RoleRef::Custom(_))
    }
}
