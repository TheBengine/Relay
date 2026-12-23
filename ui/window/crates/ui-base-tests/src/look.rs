// SPDX-License-Identifier: AGPL-3.0-or-later

//! Focus rings, settings and theme, beside the present window's own (`oracle/look.tsx`).

mod theme;

use crate::log;
use ui_base::accessibility::{self, accessibility, AccessibilityPatch, JumpSection, ScreenReaderAnnouncer};
use ui_base::state::keyboard_mode::keyboard_mode;
use ui_base::focus_ring::{FocusRing, FocusRingScope, Offset};
use ui_base::utils::json;
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

pub fn page(name: &str) -> Option<Node> {
    Some(match name {
        "focus_ring" => jsx! { <Rings /> },
        "jump" => jsx! { <JumpPage /> },
        "keyboard_mode" => jsx! { <KeyboardPage path="/channels/@me" /> },
        "keyboard_mode_auth" => jsx! { <KeyboardPage path="/login" /> },
        "theme_exists" => jsx! { <theme::ExistsPage /> },
        "theme" => jsx! { <theme::ThemePage /> },
        _ => return None,
    })
}

#[component]
fn Named(#[rest] rest: Attrs) -> Node {
    jsx! { <button type="button" id="named" {..rest}>"named"</button> }
}

#[component]
fn Rings() -> Node {
    let scroller = use_ref(|| None::<HtmlElement>);
    let (input, row, forced) = (use_ref(|| None::<web::HtmlInputElement>), use_ref(|| None::<HtmlElement>), use_ref(|| None::<HtmlElement>));
    let own = use_ref(|| None::<HtmlElement>);
    let (enabled, focused, wide) = (use_state(|| true), use_state(|| None::<bool>), use_state(|| false));
    let ring = |name: &'static str| (move |_: FocusEvent| log(name), move |_: FocusEvent| log(format!("{name}-out")));
    let (focus, blur) = ring("outer");
    let (child_focus, child_blur) = ring("child");
    jsx! {
        <div>
            <button id="enabled" type="button" onClick={move || enabled.toggle()}>"enabled"</button>
            <button id="focused" type="button" onClick={move || focused.set(Some(focused.get() != Some(true)))}>"focused"</button>
            <button id="wide" type="button" onClick={move || wide.toggle()}>"wide"</button>
            <div ref={scroller} style={style! { "position" => "relative", "height" => px(200), "width" => px(400), "overflow" => "auto" }}>
                <FocusRingScope containerRef={scroller}>
                    <FocusRing offset={-2} enabled={enabled.get()} className="extra" focusClassName="has-focus" ringClassName="mine"
                        style={style! { "color" => "red" }} data-flx="outer" {..Attrs::new().on("focusin", focus).on("focusout", blur)}>
                        <button id="a" type="button" ref={own} className="own" onFocus={child_focus} onBlur={child_blur} data-flx="child"
                            style={style! { "border-radius" => "4px 8px", "z-index" => 3, "width" => px(if wide.get() { 200 } else { 100 }) }}>"a"</button>
                    </FocusRing>
                    <FocusRing within={true} offset={Offset { top: 3.0, bottom: -4.0, ..Offset::default() }} focusWithinClassName="within" data-flx="outer-within">
                        <div tabIndex={0} id="b" style={style! { "margin-top" => px(180), "padding" => px(10) }}><input id="c" /></div>
                    </FocusRing>
                    <FocusRing focusTarget={input} ringTarget={row} offset={1.5} focusClassName="never">
                        <label ref={row} style={style! { "display" => "block" }}><input id="d" ref={input} /></label>
                    </FocusRing>
                    <FocusRing focused={focused.get()} ringTarget={forced}><p ref={forced}>"forced"</p></FocusRing>
                    <FocusRing offset={-2} data-flx="on-component"><Named /></FocusRing>
                </FocusRingScope>
            </div>
        </div>
    }
}

/// Changes settings and answers what they are then; `oracle/look.tsx` has the same.
#[wasm_bindgen]
pub fn settings(patch: &str) -> String {
    let settings = accessibility();
    let data = json::parse(patch).unwrap_or_default();
    let read = |data: &JsValue| {
        let (number, flag) = (|name| json::number_field(data, name), |name| json::bool_field(data, name));
        AccessibilityPatch {
            font_size: number("fontSize"),
            message_gutter: number("messageGutter"),
            message_group_spacing: number("messageGroupSpacing"),
            compact_message_group_spacing: number("compactMessageGroupSpacing"),
            saturation_factor: number("saturationFactor"),
            tts_rate: number("ttsRate"),
            zoom_level: number("zoomLevel"),
            custom_theme_css: json::field(data, "customThemeCss").map(|css| css.as_string().map(Str::from)),
            custom_theme_css_sync_across_devices: flag("customThemeCssSyncAcrossDevices"),
            show_neko: flag("showNeko"),
            keep_neko_still: flag("keepNekoStill"),
            show_video_seek_preview_thumbnails: flag("showVideoSeekPreviewThumbnails"),
            sync_reduced_motion_with_system: flag("syncReducedMotionWithSystem"),
            stay_interactive_when_unfocused: flag("stayInteractiveWhenUnfocused"),
            reduced_motion_override: json::field(data, "reducedMotionOverride").map(|value| value.as_bool()),
            ..Default::default()
        }
    };
    if let Some(larger) = json::bool_field(&data, "larger") {
        settings.adjust_zoom(larger);
    }
    if let Some(synced) = json::field(&data, "synced") {
        settings.apply_synced(read(&synced));
    }
    if patch == "{}" {
        settings.apply_stored_zoom();
    } else {
        settings.update_settings(read(&data));
    }
    let now: [JsValue; 14] = [
        settings.font_size().into(),
        settings.message_gutter().into(),
        settings.message_group_spacing().into(),
        settings.compact_message_group_spacing().into(),
        settings.saturation_factor().into(),
        settings.tts_rate().into(),
        settings.zoom_level().into(),
        settings.custom_theme_css().map_or(JsValue::NULL, |css| css.as_str().into()),
        settings.custom_theme_css_sync_across_devices().into(),
        settings.show_neko().into(),
        settings.keep_neko_still().into(),
        settings.show_video_seek_preview_thumbnails().into(),
        settings.use_reduced_motion().into(),
        settings.reduced_motion_override().map_or(JsValue::NULL, JsValue::from),
    ];
    json::stringify(&now.iter().collect::<js_sys::Array>())
}

/// Opens the database, as the program does before anything else.
#[wasm_bindgen]
pub async fn start_storage() {
    host::storage::app().start().await;
}
/// `elsewhere` in `run/look.mjs`: another window keeps something.
#[wasm_bindgen]
pub async fn store(key: String, value: String) {
    host::storage::app().set(&key, value);
    host::storage::app().flush().await;
}

#[component]
fn JumpPage() -> Node {
    let handled = use_ref(|| None::<HtmlElement>);
    let focus = |id: &str| dom::document().get_element_by_id(id).is_some_and(|x| x.unchecked_into::<HtmlElement>().focus().is_ok());
    use_effect((), move || {
        handled.get().map(|section| accessibility::register_jump_section_focus_handler(&section, move || focus("h2")))
    });
    use_effect((), accessibility::install_jump_section_focus_memory);
    let menu = |e: MouseEvent| {
        let id = e.target_element().map(|x| x.id()).unwrap_or_default();
        log(format!("menu {id} {},{},{}", e.client_x(), e.client_y(), e.button()));
        if id == "c1" {
            e.prevent_default();
        }
    };
    jsx! {
        <div onContextMenu={menu}>
            <div data-jump-section="messages"><a id="m0">"no link"</a><button id="m1" type="button">"m1"</button><a id="m2" href="#">"m2"</a></div>
            <div data-jump-section="channels" tabIndex={-1} id="c"><button id="c1" type="button">"c1"</button><div aria-selected="true"><button id="c2" type="button">"c2"</button></div></div>
            <div data-jump-section="composer" inert={true}><input id="i1" /></div>
            <div data-jump-section="other"><div data-jump-section-entry=""><input type="hidden" id="o0" /><input id="o1" /></div><div data-jump-section="nested"><button id="n1" type="button">"n1"</button></div></div>
            <div data-jump-section="communities" ref={handled}><button id="h1" type="button">"h1"</button><button id="h2" type="button">"h2"</button></div>
            <div data-jump-section="user-area" style={style! { "display" => "none" }}><button id="u1" type="button">"u1"</button></div>
            <ScreenReaderAnnouncer />
        </div>
    }
}

/// `oracle/look.tsx` has the same.
#[wasm_bindgen]
pub fn act(what: &str) {
    let id = |element: Option<HtmlElement>| element.map(|x| x.id()).unwrap_or_default();
    let by_id = |id: &str| dom::document().get_element_by_id(id);
    let result = match what {
        "next" => accessibility::move_to_adjacent_jump_section(true).to_string(),
        "previous" => accessibility::move_to_adjacent_jump_section(false).to_string(),
        "lost" => {
            accessibility::focus_jump_section_if_focus_lost(JumpSection::Messages);
            String::new()
        }
        "menu" => accessibility::open_context_menu_for_focused_element().to_string(),
        "say" => {
            accessibility::announce("hello");
            String::new()
        }
        "tabbable" => {
            let main = dom::document().query_selector("main").ok().flatten();
            let all = main.map(|main| accessibility::tabbable_elements(&main)).unwrap_or_default();
            all.iter().map(|x| x.id()).collect::<Vec<_>>().join(",")
        }
        "outside" => ["c", "h1", "m1"]
            .iter()
            .filter_map(|id| by_id(id))
            .flat_map(|x| [false, true].map(|after| id(accessibility::find_tabbable_outside(&x, after))))
            .collect::<Vec<_>>()
            .join(","),
        "messages" => accessibility::focus_jump_section(JumpSection::Messages).to_string(),
        _ => accessibility::focus_jump_section(JumpSection::UserArea).to_string(),
    };
    log(format!("{what}={result} {}", id(dom::document().active_element().map(|x| x.unchecked_into()))));
}

#[component]
fn KeyboardPage(path: Str) -> Node {
    let area = use_ref(|| None::<HtmlElement>);
    keyboard_mode().on_show_intro(|| {
        log("intro");
        false
    });
    ui_base::theme::use_page_classes();
    let focus = use_latest(move |()| {
        log("message box");
        area.with(|area| area.as_ref().map(|area| area.focus()));
    });
    accessibility::use_keyboard_mode_listener(accessibility::is_auth_path(&path), focus);
    let keep = move |event: KeyboardEvent| {
        if event.key() == "Tab" && area.with(|x| x.as_ref().is_some_and(|x| !x.unchecked_ref::<web::HtmlTextAreaElement>().value().is_empty())) {
            event.prevent_default();
        }
    };
    let now = format!("{} {}", keyboard_mode().enabled(), ui_base::focus_ring::rings_enabled());
    jsx! {
        <div>
            <i>{now}</i>
            <button id="b1" type="button">"b1"</button><p id="p">"text"</p><input id="i1" /><input id="k1" type="checkbox" />
            <div role="dialog"><button id="d1" type="button">"d1"</button></div>
            <textarea id="box" ref={area} data-channel-textarea="" onKeyDown={keep} />
        </div>
    }
}
