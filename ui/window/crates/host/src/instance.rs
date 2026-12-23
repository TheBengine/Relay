// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/{RuntimeConfigEffects,InstanceSnapshotStore}.ts and
// packages/instance_bootstrap/src/Discovery.ts, for the one server that a page can have: its own origin

//! What the server says about itself: `/.well-known/fluxer`.

use crate::gateway::connection;
use crate::http::{self, configure, Routing};
use rx::Obs;
use serde_json::Value;
use std::rc::Rc;
use view::Str;

const TIMEOUT: u32 = 10_000;
const API_VERSION: u64 = 1;

rx::store! { fn known() -> Obs<Option<Rc<Value>>> = Obs::new(None); }

/// The whole answer, `None` until [`resolve`] was successful once.
pub fn document() -> Option<Rc<Value>> {
    known().get()
}

/// Asks the server and applies the answer: from then on requests and the live connection know where to go.
/// Ask again to learn of changes.
pub async fn resolve() -> Result<Rc<Value>, Str> {
    let url = format!("{}/.well-known/fluxer", origin());
    let answer: Value = http::get(url).without_auth().timeout(TIMEOUT).send().await.map_err(|error| error.to_string())?;
    apply(Rc::new(answer))
}

pub fn apply(document: Rc<Value>) -> Result<Rc<Value>, Str> {
    let endpoint = |name: &str| document["endpoints"][name].as_str().map(|url| url.trim_end_matches('/').to_string());
    if document["codename"].as_str().is_some_and(|name| name != "tungsten") {
        return Err("This server requires a newer client".into());
    }
    let version = document["api_code_version"].as_u64().unwrap_or(0);
    if version < API_VERSION {
        return Err(format!("Incompatible server (code version {version}); this client requires {API_VERSION}.").into());
    }
    let base = endpoint("api_client").or_else(|| endpoint("api")).ok_or("The server names no API")?;
    let gateway = document["endpoints"]["gateway"].as_str().ok_or("The server names no gateway")?;
    configure(Some(Routing { base, version: API_VERSION as u32 }));
    connection().configure(Some(gateway.to_string().into()));
    known().set(Some(document.clone()));
    Ok(document)
}

/// What names the server in the keys of accounts.
pub(crate) fn key() -> String {
    let api = known().get_untracked().and_then(|document| normalized(document["endpoints"]["api_client"].as_str()?));
    api.unwrap_or_else(|| format!("{}/api", origin()))
}

fn normalized(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    Some(format!("{}://{}{}", scheme.to_lowercase(), host.to_lowercase(), path.trim_end_matches('/')))
}

#[cfg(target_arch = "wasm32")]
fn origin() -> String {
    view::dom::window().location().origin().unwrap_or_default()
}
#[cfg(not(target_arch = "wasm32"))]
fn origin() -> String {
    "http://relay.test".into()
}
