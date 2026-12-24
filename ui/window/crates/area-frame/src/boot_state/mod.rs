// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/{BootStateBoot,BootRevealSignal,BootStateBridge}.ts*

//! The window opens as it was closed: first a picture of the last screen, which a script in the page shows
//! (`scripts/page.py`), under it the live window with what the last visit knew, then what the server says.

mod measure;
mod rail_hint;
mod shell_hint;
mod writer;

pub use shell_hint::install as install_shell_hint;
pub use writer::install as install_writer;

use host::log::Logger;
use state::boot_state::{self, frame_composer, release_boot_reveal, BootState, FrameRecord};
use std::cell::RefCell;
use view::prelude::*;
use wasm_bindgen::prelude::*;

static LOG: Logger = Logger::new("BootState");
const READ_BUDGET_MS: f64 = 400.0;
const VISIBLE_IMAGE_DECODE_BUDGET_MS: f64 = 150.0;

mod js {
    use super::*;
    #[wasm_bindgen(module = "/src/boot_state/store.js")]
    extern "C" {
        pub fn is_usable() -> bool;
        pub fn expected_account() -> Option<String>;
        #[wasm_bindgen(catch)]
        pub async fn read(account_key: &str, budget: f64) -> Result<JsValue, JsValue>;
        pub fn keep_picture(text: &str) -> Option<String>;
        #[wasm_bindgen(catch)]
        pub async fn write(account_key: &str, payload: js_sys::Uint8Array, picture: Option<String>) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn forget(account_key: &str) -> Result<JsValue, JsValue>;
        pub fn kept_accounts() -> Vec<String>;
    }
    #[wasm_bindgen(module = "/src/boot_state/picture.js")]
    extern "C" {
        #[wasm_bindgen(catch)]
        pub async fn capture(system_dark: Option<bool>) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn decode_visible_images(deadline: f64, retain: bool, signal: &web::AbortSignal) -> Result<(), JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn when_input_settled() -> Result<(), JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn next_frame() -> Result<(), JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn idle() -> Result<(), JsValue>;
        pub fn frame_was_shown() -> bool;
        pub fn input_is_held() -> bool;
        pub fn take_away(restored: bool) -> JsValue;
        pub fn visible_sources() -> Vec<String>;
        pub fn warm_images(sources: Vec<String>);
        pub fn measure_layout() -> String;
    }
    #[wasm_bindgen(module = "/src/boot_state/input.js")]
    extern "C" {
        pub fn replay(input: &JsValue, composer: &JsValue, layout_moved: bool, flush: &Closure<dyn Fn()>);
    }
}

thread_local! {
    /// The picture that belongs to what is kept of the account.
    static PAIRED: RefCell<Option<FrameRecord>> = const { RefCell::new(None) };
}

/// Forgets what was kept of an account.
fn clear(account_key: &str) {
    PAIRED.take();
    let account_key = account_key.to_string();
    view::spawn(async move {
        if let Err(error) = js::forget(&account_key).await {
            LOG.warn(format!("What was kept of the last visit could not be taken away: {error:?}"));
        }
    });
}

async fn read(account_key: &str) -> Option<BootState> {
    let bytes = js::read(account_key, READ_BUDGET_MS).await.ok()?.dyn_into::<js_sys::Uint8Array>().ok()?;
    // As text: a second reader, for bytes, would make every struct in it once more (docs/MEASURES.md).
    match serde_json::from_str(&String::from_utf8_lossy(&bytes.to_vec())) {
        Ok(kept) => Some(kept),
        Err(error) => {
            LOG.warn(format!("What was kept of the last visit cannot be read: {error}"));
            clear(account_key);
            None
        }
    }
}

/// `restoreBootState`: before the server is asked. True when the stores hold the last visit now.
pub async fn restore() -> bool {
    let Some(account_key) = js::expected_account() else { return false };
    let Some(kept) = read(&account_key).await else { return false };
    js::warm_images(kept.images.clone());
    if *kept.account_key != *account_key || host::instance::apply(kept.instance()).is_err() {
        return false;
    }
    host::session::session().initialize().await;
    PAIRED.replace(kept.frame.clone());
    ui::utils::image_cache_utils::remember_restored_images(kept.images.clone());
    let restored = boot_state::hydrate(kept);
    if !restored {
        clear(&account_key);
    }
    restored
}

/// What `input.js` asks of the text field.
fn composer() -> JsValue {
    let Some(composer) = frame_composer() else { return JsValue::NULL };
    let answers = js_sys::Object::new();
    let answer = |name: &str, value: JsValue| {
        let _ = js_sys::Reflect::set(&answers, &name.into(), &value);
    };
    let of = composer.clone();
    answer("ready", Closure::<dyn Fn() -> bool>::new(move || of.text().is_some()).into_js_value());
    let of = composer.clone();
    answer("text", Closure::<dyn Fn() -> Option<String>>::new(move || of.text()).into_js_value());
    let of = composer.clone();
    answer("root", Closure::<dyn Fn() -> Option<web::HtmlElement>>::new(move || of.root()).into_js_value());
    let of = composer.clone();
    let apply = move |text: String, focused: bool, anchor: i32, focus: i32| of.apply(&text, focused.then_some((anchor, focus)));
    answer("apply", Closure::<dyn Fn(String, bool, i32, i32)>::new(apply).into_js_value());
    answer("send", Closure::<dyn Fn(web::KeyboardEvent)>::new(move |enter| composer.send(enter)).into_js_value());
    answers.into()
}

/// `BootRevealSignal`: the live window is drawn. As soon as it can be seen, the picture goes and what was done on it
/// is done here.
pub async fn reveal(restored: bool) {
    let deadline = dom::window().performance().map_or(0.0, |clock| clock.now()) + VISIBLE_IMAGE_DECODE_BUDGET_MS;
    let is_streaming = || rx::untracked(|| state::streamer_mode().enabled());
    if restored && !is_streaming() {
        if let Ok(controller) = web::AbortController::new() {
            let signal = controller.signal();
            let _ = js::next_frame().await;
            let _ = js::decode_visible_images(deadline, true, &signal).await;
            let kept_layout = PAIRED.with_borrow(|frame| frame.as_ref()?.layout.clone());
            let layout_moved = js::input_is_held() && kept_layout.is_none_or(|layout| layout != js::measure_layout());
            let _ = js::when_input_settled().await;
            let input = js::take_away(!is_streaming());
            if input.is_object() {
                js::replay(&input, &composer(), layout_moved, &Closure::new(view::flush));
            }
        }
    }
    js::take_away(false);
    release_boot_reveal();
}
