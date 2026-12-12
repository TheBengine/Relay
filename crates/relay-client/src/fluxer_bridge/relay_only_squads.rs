//! Squads (`squads.*`, R35): named whisper groups saved on this PC per
//! community, with the egui squads window's rules (`crate::app::squads`).
//! The page speaks Fluxer user ids; this file turns them into Relay ids of
//! the selected community and back. Whispering to a squad is the voice area's.

use super::super::{media, Core};
use crate::app::squads::{Squads, MAX_MEMBERS, MAX_NAME, MAX_SQUADS};
use crate::community::SavedCommunity;
use relay_fluxer_bridge::ids::Kind;
use relay_fluxer_bridge::relay_host::dispatch::param_str;
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, ErrorCode};
use relay_fluxer_bridge::Ids;
use serde_json::{json, Value};

pub(super) fn register(d: &mut Dispatcher<Core>) {
    d.register("squads.list", list)
        .register("squads.create", |core, params| {
            change(core, params, |squads, scope, _| squads.create(scope, param_str(params, "name")?).map(drop).map_err(refused))
        })
        .register("squads.rename", |core, params| {
            change(core, params, |squads, scope, _| {
                squads.rename(scope, param_str(params, "from")?, param_str(params, "to")?).map(drop).map_err(refused)
            })
        })
        .register("squads.delete", |core, params| {
            change(core, params, |squads, scope, _| squads.delete(scope, param_str(params, "name")?).map_err(refused))
        })
        .register("squads.add", |core, params| {
            change(core, params, |squads, scope, user| {
                let user = user.ok_or_else(|| ApiError::field("user_id", "Relay does not know that person."))?;
                squads.add(scope, param_str(params, "name")?, &user).map_err(refused)
            })
        })
        .register("squads.remove", |core, params| {
            change(core, params, |squads, scope, user| {
                let user = user.ok_or_else(|| ApiError::field("user_id", "Relay does not know that person."))?;
                squads.remove(scope, param_str(params, "name")?, &user).map_err(refused)
            })
        });
}

fn refused(error: crate::app::squads::SquadError) -> ApiError {
    ApiError::new(ErrorCode::Failed, error.text())
}

/// The selected community: its server id, own user id and squad scope (the
/// same scope egui keeps per-person volume and squads under).
struct Here {
    server_id: String,
    own: String,
    scope: String,
}

fn here(core: &mut Core, params: &Value) -> Result<Here, ApiError> {
    let community = super::community_of(core, params);
    let (bootstrap, url) = super::selected(core, community.as_deref())
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    let saved: Vec<SavedCommunity> = media::prefs_get("communities").unwrap_or_default();
    Ok(Here {
        scope: crate::community::conversation_scope(&saved, url, &bootstrap.server_id, &bootstrap.user.id),
        server_id: bootstrap.server_id.clone(),
        own: bootstrap.user.id.clone(),
    })
}

/// A Fluxer user id of the selected community as a Relay user id.
fn relay_user(core: &mut Core, here: &Here, snowflake: &str) -> Option<String> {
    let key = Ids::relay_id(&*core.ids(), Kind::User, snowflake)?;
    if key == relay_fluxer_bridge::world::OWN_USER_KEY {
        return Some(here.own.clone());
    }
    let (server, user) = key.split_once('/')?;
    (server == here.server_id).then(|| user.to_owned())
}

fn fluxer_user(core: &mut Core, here: &Here, user: &str) -> String {
    let key = if user == here.own {
        relay_fluxer_bridge::world::OWN_USER_KEY.to_owned()
    } else {
        format!("{}/{user}", here.server_id)
    };
    Ids::existing(&*core.ids(), Kind::User, &key).unwrap_or_default()
}

fn member_name(core: &Core, server_id: &str, user: &str) -> String {
    core.server(server_id)
        .and_then(|b| b.members.iter().find(|m| m.id == user))
        .map_or_else(
            || "Former member".to_owned(),
            // As egui's profile_ui::display_name.
            |m| if m.profile.display_name.trim().is_empty() { m.username.clone() } else { m.profile.display_name.clone() },
        )
}

fn view(core: &mut Core, here: &Here, person: Option<String>) -> Value {
    let squads: Squads = media::prefs_get("squads").unwrap_or_default();
    let list: Vec<Value> = squads
        .list(&here.scope)
        .iter()
        .map(|squad| {
            let members: Vec<Value> = squad
                .members
                .iter()
                .map(|user| json!({"user_id": fluxer_user(core, here, user), "name": member_name(core, &here.server_id, user)}))
                .collect();
            json!({"name": squad.name, "members": members})
        })
        .collect();
    let person = person.map(|user| json!({"user_id": fluxer_user(core, here, &user), "name": member_name(core, &here.server_id, &user)}));
    json!({
        "squads": list,
        "person": person,
        "max_squads": MAX_SQUADS,
        "max_members": MAX_MEMBERS,
        "max_name": MAX_NAME,
    })
}

fn person_of(core: &mut Core, here: &Here, params: &Value) -> Option<String> {
    let snowflake = params.get("user_id").and_then(Value::as_str)?;
    relay_user(core, here, snowflake)
}

fn list(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let here = here(core, params)?;
    let person = person_of(core, &here, params);
    Ok(view(core, &here, person))
}

fn change(
    core: &mut Core,
    params: &Value,
    apply: impl FnOnce(&mut Squads, &str, Option<String>) -> Result<(), ApiError>,
) -> Result<Value, ApiError> {
    let here = here(core, params)?;
    let person = person_of(core, &here, params);
    let mut squads: Squads = media::prefs_get("squads").unwrap_or_default();
    apply(&mut squads, &here.scope, person.clone())?;
    media::prefs_set("squads", &squads).map_err(|error| ApiError::failed(format!("Could not save squads: {error}")))?;
    Ok(view(core, &here, person))
}
