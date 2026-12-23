// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for parts of `ui` and `ui-base` until they are there. Nothing outside this crate uses it.

use base::tr;
use icons::{CheckCircleIcon, ClipboardIcon};
use rx::Obs;
use std::cell::{Cell, RefCell};
use ui::FocusRing;
use view::prelude::*;

/// `features/ui/tooltip/Tooltip.tsx`, without the tooltip itself.
#[component]
pub fn Tooltip(
    text: Callback<(), Node>,
    #[default("top")] position: &'static str,
    #[default(0)] delay: i32,
    max_width: Option<&'static str>,
    children: Node,
) -> Node {
    let _ = (text, position, delay, max_width);
    children
}

async fn write_clipboard_text(text: String) -> Result<(), JsValue> {
    wasm_bindgen_futures::JsFuture::from(dom::window().navigator().clipboard().write_text(&text)).await.map(drop)
}

// `features/ui/components/CopyButton.tsx`; the toast of `TextCopyCommands` is missing.
#[component]
pub fn CopyButton(
    value: Str,
    label: Str,
    class_name: Option<Str>,
    visible_class_name: Option<Str>,
    button_class_name: Option<Str>,
    icon_class_name: Option<Str>,
    disabled: bool,
) -> Node {
    let copied = use_state(|| false);
    let reset = use_ref(|| None::<Timer>);
    let copy = move || {
        let value = value.to_string();
        view::spawn(async move {
            let _ = write_clipboard_text(value).await;
        });
        copied.set(true);
        reset.set(Some(Timer::after(2000, move || copied.set(false))));
    };
    let is_copied = copied.get();
    jsx! {
        <div className={cx![class_name, is_copied.then_some(visible_class_name).flatten()]} data-flx="ui.copy-button.div">
            <FocusRing offset={-2.0} data-flx="ui.copy-button.focus-ring">
                <button
                    type="button"
                    onClick={copy}
                    onKeyDown={|e: KeyboardEvent| if is_activation_key(&e.key()) { e.stop_propagation() }}
                    aria-label={if is_copied { tr!("Copied") } else { label }}
                    className={button_class_name}
                    disabled={disabled}
                    data-flx="ui.copy-button.button.copy"
                >
                    {if is_copied {
                        jsx! { <CheckCircleIcon className={icon_class_name} data-flx="ui.copy-button.check-circle-icon" /> }
                    } else {
                        jsx! { <ClipboardIcon className={icon_class_name} data-flx="ui.copy-button.clipboard-icon" /> }
                    }}
                </button>
            </FocusRing>
        </div>
    }
}

/// `isKeyboardActivationKey`
pub fn is_activation_key(key: &str) -> bool {
    matches!(key, "Enter" | " " | "Space" | "Spacebar")
}

/// `NativeUtils.openExternalUrl`, without what the desktop window and signed attachments add.
pub fn open_external_url(url: &str) {
    const BLOCKED: [&str; 8] =
        ["file:", "javascript:", "vbscript:", "data:", "about:", "chrome:", "ms-cxh:", "ms-cxh-full:"];
    let Ok(url) = web_sys::Url::new(url.trim()) else { return };
    if !BLOCKED.contains(&url.protocol().as_str()) {
        let _ = dom::window().open_with_url_and_target_and_features(&url.href(), "_blank", "noopener,noreferrer");
    }
}

thread_local! {
    static SECOND: Obs<f64> = Obs::new(second());
    static WATCHERS: Cell<usize> = const { Cell::new(0) };
    static CLOCK: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

fn second() -> f64 {
    (base::time::now() / 1000.0).floor()
}

fn tick() {
    if !dom::document().hidden() {
        SECOND.with(|now| now.set(second()));
    }
}

/// `Tick.nowSecond`: the time in seconds; who reads it is drawn again every second while [`keep_ticking`] is held.
pub fn now_second() -> f64 {
    SECOND.with(Obs::get)
}

pub fn keep_ticking() -> Cleanup {
    WATCHERS.with(|watchers| watchers.set(watchers.get() + 1));
    if WATCHERS.with(Cell::get) == 1 {
        tick();
        CLOCK.with(|clock| clock.replace(Some(Timer::every(1000, tick))));
    }
    Cleanup::new(|| {
        WATCHERS.with(|watchers| watchers.set(watchers.get() - 1));
        if WATCHERS.with(Cell::get) == 0 {
            CLOCK.with(RefCell::take);
        }
    })
}
