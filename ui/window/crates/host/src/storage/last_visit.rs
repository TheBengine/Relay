// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/BootStateBridge.ts

//! The messages that were shown last, by channel, to have them before the server answers. Sealed on the disk.

use super::{complain, Failure};
use wasm_bindgen::prelude::*;

mod js {
    use super::*;
    #[wasm_bindgen(module = "/src/storage/last_visit.js")]
    extern "C" {
        #[wasm_bindgen(catch)]
        pub async fn read(account: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn write(account: &str, pages: Vec<String>, keep: Vec<String>) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn forget(account: &str) -> Result<JsValue, JsValue>;
    }
}

fn failed(what: &str, error: &JsValue) -> Failure {
    let text = format!("The last visit could not be {what}: {error:?}");
    complain(&text);
    text.into()
}

/// Channel and text. Nothing where the browser keeps nothing.
pub async fn read(account: &str) -> Vec<(String, String)> {
    if cfg!(not(target_arch = "wasm32")) {
        return Vec::new();
    }
    let all = match js::read(account).await {
        Ok(all) => js_sys::Array::from(&all),
        Err(error) => {
            failed("read", &error);
            return Vec::new();
        }
    };
    let texts: Vec<String> = all.iter().filter_map(|text| text.as_string()).collect();
    texts.chunks_exact(2).map(|pair| (pair[0].clone(), pair[1].clone())).collect()
}

/// Writes `pages` and forgets the channels that are not in `keep`.
pub async fn write(account: &str, pages: Vec<(String, String)>, keep: Vec<String>) -> Result<(), Failure> {
    if cfg!(not(target_arch = "wasm32")) {
        return Ok(());
    }
    let pages = pages.into_iter().flat_map(|(channel, text)| [channel, text]).collect();
    js::write(account, pages, keep).await.map(drop).map_err(|error| failed("written", &error))
}

pub async fn forget(account: &str) {
    if cfg!(target_arch = "wasm32") {
        if let Err(error) = js::forget(account).await {
            failed("forgotten", &error);
        }
    }
}
