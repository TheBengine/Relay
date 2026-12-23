// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/state/{AccountStorage,StoredAccountRecord,BrowserAccountFallbackStore}.ts

//! The accounts that this window knows, each with its token.

use crate::log::Logger;
use crate::storage::raw;
use base::Id;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use view::Str;

static LOG: Logger = Logger::new("AccountStorage");

/// Used where the browser gives no database.
const FALLBACK: &str = "fluxer:accounts:fallback";

/// What the list of accounts shows of a person.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserData {
    pub username: Str,
    pub discriminator: Str,
    #[serde(default)]
    pub global_name: Option<Str>,
    #[serde(default)]
    pub email: Option<Str>,
    #[serde(default)]
    pub avatar: Option<Str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    /// The server and the user id; settings of the account are kept under it.
    pub key: Str,
    pub user_id: Id,
    pub token: Str,
    pub user_data: Option<UserData>,
    /// The status that the person chose, as the `LocalPresence` store writes it.
    pub presence_intent: Option<Value>,
    pub last_active: f64,
    /// The server still accepted the token the last time.
    pub is_valid: bool,
    pub position: Option<u32>,
}

pub(super) fn account_key(user_id: Id) -> Str {
    format!("{}::{user_id}", crate::instance::key()).into()
}

fn read(record: &Value) -> Option<Account> {
    let user_id = Id::parse(record["userId"].as_str()?)?;
    let key = account_key(user_id);
    // An account of another server cannot be used from this page.
    if record["storageKey"].as_str().is_some_and(|stored| stored != &*key) {
        return None;
    }
    let optional = |name: &str| record.get(name).filter(|value| !value.is_null()).cloned();
    Some(Account {
        key,
        user_id,
        token: record["token"].as_str().unwrap_or_default().to_string().into(),
        user_data: optional("userData").and_then(|data| serde_json::from_value(data).ok()),
        presence_intent: optional("presenceIntent"),
        last_active: record["lastActive"].as_f64().unwrap_or(0.0),
        is_valid: record["isValid"].as_bool().unwrap_or(true),
        position: record["switcherPosition"].as_u64().and_then(|position| position.try_into().ok()),
    })
}

pub(super) async fn list() -> Vec<Account> {
    let text = match store::list().await {
        Ok(text) => text,
        Err(error) => {
            LOG.warn(format_args!("Using localStorage for accounts: {error}"));
            raw::get(FALLBACK).unwrap_or_default()
        }
    };
    let records: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
    records.iter().filter_map(read).collect()
}

/// The whole account.
pub(super) async fn save(account: &Account) -> Result<(), String> {
    let mut change = json!({
        "userId": account.user_id,
        "storageKey": account.key,
        "token": account.token,
        "lastActive": account.last_active,
        "isValid": account.is_valid,
        "presenceIntent": account.presence_intent,
    });
    if let Some(data) = &account.user_data {
        change["userData"] = json!(data);
    }
    // The present window finds the rest of the server's description again from this address.
    let initial = json!({
        "localStorageData": {},
        "managedStorageData": {},
        "instance": {"apiEndpoint": crate::instance::key()},
    });
    put(account.user_id, change, Some(initial)).await
}

/// Only these fields, and only if the account is there.
pub(super) async fn change(user_id: Id, change: Value) {
    if let Err(error) = put(user_id, change, None).await {
        LOG.warn(format_args!("An account was not changed: {error}"));
    }
}

async fn put(user_id: Id, change: Value, initial: Option<Value>) -> Result<(), String> {
    let id = user_id.to_string();
    let first = initial.as_ref().map(Value::to_string).unwrap_or_default();
    match store::put(&id, &change.to_string(), &first).await {
        Err(error) if error.contains(UNAVAILABLE) => {}
        result => return result,
    }
    let mut records = fallback();
    let at = records.iter().position(|record| record["userId"].as_str() == Some(&id));
    let mut record = match (at, initial) {
        (Some(at), _) => records.remove(at),
        (None, Some(initial)) => initial,
        (None, None) => return Ok(()),
    };
    if let (Some(record), Value::Object(change)) = (record.as_object_mut(), change) {
        record.extend::<Map<_, _>>(change);
    }
    records.push(record);
    raw::set(FALLBACK, Some(&Value::from(records).to_string()));
    Ok(())
}

pub(super) async fn delete(user_id: Id) -> Result<(), String> {
    let id = user_id.to_string();
    match store::remove(&id).await {
        Err(error) if error.contains(UNAVAILABLE) => {}
        result => return result,
    }
    let mut records = fallback();
    records.retain(|record| record["userId"].as_str() != Some(&id));
    raw::set(FALLBACK, Some(&Value::from(records).to_string()));
    Ok(())
}

fn fallback() -> Vec<Value> {
    raw::get(FALLBACK).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Stands in the error of a browser that has no database.
const UNAVAILABLE: &str = "no account database";

#[cfg(target_arch = "wasm32")]
mod store {
    use std::cell::Cell;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(module = "/src/session/accounts.js")]
    extern "C" {
        #[wasm_bindgen(catch, js_name = list)]
        async fn list_records() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch, js_name = put)]
        async fn put_record(user_id: &str, change: &str, initial: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch, js_name = remove)]
        async fn remove_record(user_id: &str) -> Result<JsValue, JsValue>;
    }

    // Decided by the first answer: a database that has opened once is not given up later.
    thread_local!(static AVAILABLE: Cell<Option<bool>> = const { Cell::new(None) });

    fn check<T>(result: Result<T, JsValue>) -> Result<T, String> {
        if result.is_ok() || AVAILABLE.get().is_none() {
            AVAILABLE.set(Some(result.is_ok()));
        }
        result.map_err(|error| match AVAILABLE.get() {
            Some(false) => format!("{}: {error:?}", super::UNAVAILABLE),
            _ => format!("{error:?}"),
        })
    }

    pub async fn list() -> Result<String, String> {
        check(list_records().await).map(|text| text.as_string().unwrap_or_default())
    }
    pub async fn put(user_id: &str, change: &str, initial: &str) -> Result<(), String> {
        check(put_record(user_id, change, initial).await).map(drop)
    }
    pub async fn remove(user_id: &str) -> Result<(), String> {
        check(remove_record(user_id).await).map(drop)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod store {
    use super::UNAVAILABLE;

    pub async fn list() -> Result<String, String> {
        Err(UNAVAILABLE.into())
    }
    pub async fn put(_user_id: &str, _change: &str, _initial: &str) -> Result<(), String> {
        Err(UNAVAILABLE.into())
    }
    pub async fn remove(_user_id: &str) -> Result<(), String> {
        Err(UNAVAILABLE.into())
    }
}
