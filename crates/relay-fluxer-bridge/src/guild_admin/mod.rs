//! Communities and their administration: guild settings, channels and
//! categories, roles and permissions, members (kick, ban, timeouts),
//! invitations, audit log, reports, webhooks, emoji and stickers, and
//! per-community notification settings.
//!
//! Mapping and the list of what Relay lacks:
//! `docs/fluxer-ui/server-admin-mapping.md`.
pub mod caps;
pub mod events;
pub mod invites;
pub mod model;
pub mod perms;
pub mod plan;
pub mod reports;
pub mod routes;
pub mod view;

pub use caps::Capabilities;
pub use plan::{respond, Fetch, Method, Mode, Plan, RelayCall, Reply, Report};
pub use routes::route;
pub use view::{AdminMember, Category, CommunityView};

#[cfg(test)]
mod tests;
