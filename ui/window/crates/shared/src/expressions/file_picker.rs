// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/FilePickerUtils.ts and platform/utils/BlobDataUrl.ts

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web::{Blob, File, FileReader, HtmlInputElement};

/// The files chosen; none when the person changes their mind.
pub async fn open_file_picker(accept: &str, multiple: bool) -> Vec<File> {
    let document = dom::document();
    let Ok(input) = document.create_element("input").map(|input| input.unchecked_into::<HtmlInputElement>()) else { return Vec::new() };
    input.set_type("file");
    input.set_multiple(multiple);
    if !accept.is_empty() {
        input.set_accept(accept);
    }
    let style = input.style();
    for (name, value) in [("position", "fixed"), ("left", "-9999px"), ("opacity", "0"), ("pointer-events", "none")] {
        let _ = style.set_property(name, value);
    }
    if let Some(body) = document.body() {
        let _ = body.append_child(&input);
    }
    let listeners = Rc::new(RefCell::new(Vec::new()));
    let answered = js_sys::Promise::new(&mut |done, _| {
        for kind in ["change", "cancel"] {
            let done = done.clone();
            listeners.borrow_mut().push(Listener::new(&input, kind, move |_: web::Event| {
                let _ = done.call0(&JsValue::NULL);
            }));
        }
        input.click();
    });
    let _ = JsFuture::from(answered).await;
    listeners.borrow_mut().clear();
    let files = input.files();
    input.remove();
    files.map(|files| (0..files.length()).filter_map(|at| files.get(at)).collect()).unwrap_or_default()
}

/// `readBlobAsDataUrl`
pub async fn read_blob_as_data_url(blob: &Blob) -> Result<Str, JsValue> {
    let reader = FileReader::new()?;
    let mut listeners = Vec::new();
    let read = js_sys::Promise::new(&mut |done, failed| {
        for (kind, then) in [("load", done), ("error", failed)] {
            listeners.push(Listener::new(&reader, kind, move |_: web::Event| {
                let _ = then.call0(&JsValue::NULL);
            }));
        }
    });
    reader.read_as_data_url(blob)?;
    JsFuture::from(read).await?;
    reader.result()?.as_string().map(Str::from).ok_or(JsValue::NULL)
}

pub async fn read_blob_bytes(blob: &Blob) -> Result<Vec<u8>, JsValue> {
    let buffer = JsFuture::from(blob.array_buffer()).await?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}
