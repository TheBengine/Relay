// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/AutoResizingTextarea.tsx

use super::text_input_edit_utils::{replace_selected_text, EditableTextInput};
use view::prelude::*;
use view::wasm_bindgen::{self, prelude::wasm_bindgen};
use view::web::{CssStyleDeclaration, HtmlTextAreaElement, ResizeObserverEntry, ResizeObserverSize};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = CSS, js_name = supports, catch)]
    fn css_supports(condition: &str) -> Result<bool, JsValue>;
}

/// The browser makes the field as high as its text by itself.
fn supports_field_sizing_content() -> bool {
    css_supports("field-sizing: content").unwrap_or(false)
}

fn property(style: &CssStyleDeclaration, name: &str) -> String {
    style.get_property_value(name).unwrap_or_default()
}

fn number(style: &CssStyleDeclaration, name: &str) -> Option<f64> {
    property(style, name).trim_end_matches("px").parse().ok().filter(|number: &f64| number.is_finite())
}

fn sum(style: &CssStyleDeclaration, names: [&str; 2]) -> f64 {
    names.iter().filter_map(|name| number(style, name)).sum()
}

fn line_height(style: &CssStyleDeclaration) -> f64 {
    number(style, "line-height").unwrap_or_else(|| number(style, "font-size").unwrap_or(16.0) * 1.2)
}

fn borders(style: &CssStyleDeclaration) -> f64 {
    sum(style, ["border-top-width", "border-bottom-width"])
}

fn is_border_box(style: &CssStyleDeclaration) -> bool {
    property(style, "box-sizing") == "border-box"
}

/// The lowest and the highest it may be.
fn row_constraints(style: &CssStyleDeclaration, rows: (Option<f64>, Option<f64>)) -> (Option<f64>, Option<f64>) {
    let extra = if is_border_box(style) { sum(style, ["padding-top", "padding-bottom"]) + borders(style) } else { 0.0 };
    let height = |rows: Option<f64>| rows.map(|rows| line_height(style) * rows + extra);
    (height(rows.0), height(rows.1))
}

fn normalize_value_for_measurement(value: String) -> String {
    if !value.contains('\n') {
        return value;
    }
    let lines: Vec<&str> = value.split('\n').map(|line| if line.is_empty() { "\u{200b}" } else { line }).collect();
    lines.join("\n")
}

fn computed(element: &HtmlTextAreaElement) -> Option<CssStyleDeclaration> {
    dom::window().get_computed_style(element).ok().flatten()
}

fn make_measure_element() -> Option<HtmlTextAreaElement> {
    let element: HtmlTextAreaElement = dom::document().create_element("textarea").ok()?.unchecked_into();
    let _ = element.set_attribute("aria-hidden", "true");
    element.set_tab_index(-1);
    let style = element.style();
    for (name, value) in [
        ("position", "absolute"),
        ("top", "0"),
        ("left", "-9999px"),
        ("height", "0px"),
        ("overflow", "hidden"),
        ("visibility", "hidden"),
        ("pointer-events", "none"),
        ("z-index", "-1"),
    ] {
        let _ = style.set_property(name, value);
    }
    let _ = dom::body().append_child(&element);
    Some(element)
}

const MEASURED: &[&str] = &[
    "box-sizing", "font", "font-family", "font-size", "font-weight", "font-style", "letter-spacing", "text-transform",
    "text-rendering", "line-height", "white-space", "word-break", "padding-top", "padding-bottom", "padding-left",
    "padding-right", "border-top-width", "border-bottom-width", "border-left-width", "border-right-width",
    "border-top-style", "border-bottom-style", "border-left-style", "border-right-style", "border-top-color",
    "border-bottom-color", "border-left-color", "border-right-color", "border-radius",
];

fn sync_measure_styles(measure: &HtmlTextAreaElement, style: &CssStyleDeclaration, width: f64) {
    let own = measure.style();
    let or = |name: &str, usual: &str| Some(property(style, name)).filter(|value| !value.is_empty()).unwrap_or(usual.into());
    for name in MEASURED {
        let _ = own.set_property(name, &property(style, name));
    }
    let _ = own.set_property("width", &format!("{width}px"));
    let _ = own.set_property("overflow-wrap", &or("overflow-wrap", "normal"));
    let _ = own.set_property("tab-size", &or("tab-size", "8"));
}

fn width_of(entry: &ResizeObserverEntry) -> f64 {
    let size = entry.border_box_size().get(0);
    match size.dyn_ref::<ResizeObserverSize>() {
        Some(size) => size.inline_size(),
        None => entry.content_rect().width(),
    }
}

/// A `<textarea>` as high as its text, between `min_rows` and `max_rows`.
/// `on_height_change` is given the height and the height of a row.
#[component]
pub fn TextareaAutosize(
    min_rows: Option<f64>,
    max_rows: Option<f64>,
    style: Option<Style>,
    on_height_change: Option<Callback<(f64, f64)>>,
    rows: Option<u32>,
    #[default("soft")] wrap: Str,
    #[rest] mut rest: Attrs,
) -> Node {
    let shown_rows = rows.unwrap_or(1);
    let min_rows = min_rows.or(Some(f64::from(shown_rows)));
    let native = supports_field_sizing_content();
    let element = use_ref(|| None::<HtmlTextAreaElement>);
    let measure = use_ref(|| None::<HtmlTextAreaElement>);
    let told = use_latest(move |height: (f64, f64)| {
        if let Some(on_height_change) = &on_height_change {
            on_height_change.call(height)
        }
    });
    let last_width = use_ref(|| None::<f64>);
    let last_emitted = use_ref(|| None::<f64>);
    let waiting = use_ref(|| None::<Frame>);

    use_effect(native, move || {
        if native {
            return None;
        }
        measure.set(make_measure_element());
        Some(move || {
            if let Some(measure) = measure.take() {
                measure.remove();
            }
        })
    });
    let emit = use_callback((), move |(height, row): (f64, f64)| {
        if last_emitted.replace(Some(height)) != Some(height) {
            told.call((height, row));
        }
    });
    let emit_height_if_changed = use_callback((), with!((emit) move |()| {
        let Some(element) = element.get() else { return };
        let Some(style) = computed(&element) else { return };
        emit.call((element.get_bounding_client_rect().height().round(), line_height(&style)));
    }));
    use_effect((min_rows, max_rows), move || {
        let Some(element) = element.get() else { return };
        let Some(style) = computed(&element) else { return };
        let (min, max) = row_constraints(&style, (min_rows, max_rows));
        for (name, height) in [("min-height", min), ("max-height", max)] {
            if let Some(height) = height {
                let _ = element.style().set_property(name, &format!("{height}px"));
            }
        }
    });
    use_effect(native, move || {
        let Some(element) = element.get() else { return };
        let _ = match native {
            true => element.style().set_property("field-sizing", "content"),
            false => element.style().remove_property("field-sizing").map(drop),
        };
    });
    let resize = use_callback((min_rows, max_rows, native), with!((emit_height_if_changed, emit) move |()| {
        if native {
            return emit_height_if_changed.run();
        }
        let (Some(element), Some(measure)) = (element.get(), measure.get()) else { return };
        let Some(style) = computed(&element) else { return };
        let (min, max) = row_constraints(&style, (min_rows, max_rows));
        let row = line_height(&style);
        let border = if is_border_box(&style) { borders(&style) } else { 0.0 };
        let width = last_width.get().unwrap_or_else(|| element.get_bounding_client_rect().width());
        sync_measure_styles(&measure, &style, width);
        let value = normalize_value_for_measurement(element.value());
        if measure.value() != value {
            measure.set_value(&value);
        }
        let mut height = f64::from(measure.scroll_height()) + border;
        height = min.map_or(height, |min| height.max(min));
        height = max.map_or(height, |max| height.min(max)).round();
        let shown = format!("{height}px");
        if property(&element.style(), "height") != shown {
            let _ = element.style().set_property("height", &shown);
        }
        emit.call((height, row));
    }));
    let schedule_resize = use_callback((min_rows, max_rows, native), move |()| {
        if waiting.with(Option::is_none) {
            let resize = resize.clone();
            waiting.set(Some(Frame::next(move |_| {
                waiting.set(None);
                resize.run();
            })));
        }
    });
    use_effect((), move || move || waiting.set(None));
    use_effect((native, schedule_resize.clone()), with!((schedule_resize) move || {
        let element = element.get()?;
        Some(ResizeWatch::new(&[&element], move |entries| {
            let Some(entry) = entries.first() else { return };
            let width = width_of(entry);
            if last_width.replace(Some(width)) != Some(width) {
                schedule_resize.run();
            } else if native {
                emit_height_if_changed.run();
            }
        }))
    }));
    use_effect(
        (schedule_resize.clone(), rest.text("value"), rest.text("default_value"), rows),
        with!((schedule_resize) move || schedule_resize.run()),
    );

    let on_input = rest.take_handler("input");
    let on_paste = rest.take_handler("paste");
    let paste = move |e: ClipboardEvent| {
        if let Some(on_paste) = &on_paste {
            on_paste.call(e.fired());
        }
        if e.default_prevented() {
            return;
        }
        let pasted = e.clipboard_data().and_then(|data| data.get_data("text/plain").ok()).unwrap_or_default();
        if pasted.contains('\t') {
            e.prevent_default();
            let field = EditableTextInput::Textarea(e.current());
            replace_selected_text(&field, &pasted.replace('\t', "    "));
        }
    };
    let usual = style! {
        "min-width" => "0",
        "max-width" => "100%",
        "overflow-x" => "hidden",
        "overflow-y" => if max_rows.is_some_and(|rows| rows != 0.0) { "auto" } else { "hidden" },
        "white-space" => "pre-wrap",
        "overflow-wrap" => "anywhere",
        "word-break" => "break-word",
    };
    jsx! {
        <textarea
            data-flx="platform.auto-resizing-textarea.textarea-autosize.textarea.input"
            {..rest}
            ref={element}
            rows={shown_rows}
            wrap={wrap}
            style={usual.merge(style.unwrap_or_default())}
            onInput={move |e: InputEvent| {
                schedule_resize.run();
                if let Some(on_input) = &on_input {
                    on_input.call(e.fired());
                }
            }}
            onPaste={paste}
        />
    }
}
