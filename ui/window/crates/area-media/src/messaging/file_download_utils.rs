// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/FileDownloadUtils.ts, app/relay/host/RelayFiles.ts and
// forum/utils/MediaDownloadPolicy.ts. Of the ways to save, Relay's own and the plain link are here.

use super::media_viewer_item_utils::MediaKind;
use base::{tr, Id, Str};
use host::relay::{self, RelayError};
use state::forum::forum_channel_utils::{get_post_forum, hides_media_downloads};
use std::cell::RefCell;
use ui::commands::toast_commands;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;

fn default_extension_for(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Gif => ".gif",
        MediaKind::Image => ".png",
        MediaKind::Video | MediaKind::Gifv => ".mp4",
        MediaKind::Audio => ".mp3",
        MediaKind::File => "",
    }
}

fn apply_default_extension(name: &str, kind: MediaKind) -> String {
    let extension = default_extension_for(kind);
    match name.rsplit_once('.') {
        None => format!("{name}{extension}"),
        Some((stem, ending)) if kind == MediaKind::Gif && !ending.eq_ignore_ascii_case("gif") => format!("{stem}{extension}"),
        Some(_) => name.to_owned(),
    }
}

fn derive_suggested_name(src: &str, kind: MediaKind, filename: Option<&str>) -> String {
    if let Some(name) = filename.filter(|name| !name.is_empty()) {
        return apply_default_extension(name, kind);
    }
    let path = web_sys::Url::new(src).map(|url| url.pathname()).unwrap_or_default();
    match path.split('/').rfind(|part| !part.is_empty()) {
        Some(last) => {
            let decoded = js_sys::decode_uri_component(last).ok().and_then(|name| name.as_string());
            apply_default_extension(&decoded.unwrap_or_else(|| last.to_owned()), kind)
        }
        None => format!("download{}", default_extension_for(kind)),
    }
}

/// A file Relay itself serves to this window. Its address means nothing anywhere else.
pub fn is_relay_media_url(src: &str) -> bool {
    if src.is_empty() || !relay::is_connected() {
        return false;
    }
    let here = dom::window().location();
    let url = web_sys::Url::new_with_base(src, &here.href().unwrap_or_default());
    url.is_ok_and(|url| here.origin().is_ok_and(|origin| origin == url.origin()))
}

/// The attachment in Relay's own address, so that its real name can be used.
fn attachment_of(src: &str) -> Option<String> {
    let after = src.split_once("/media/attachments/")?.1;
    let id: String = after.chars().take_while(char::is_ascii_digit).collect();
    (!id.is_empty()).then_some(id)
}

/// A voice message arrives as Ogg Opus, whatever its name in Relay ends with.
fn saved_name(name: &str, content_type: &str) -> String {
    if !content_type.starts_with("audio/ogg") {
        return name.to_owned();
    }
    format!("{}.ogg", name.rsplit_once('.').map_or(name, |(stem, _)| stem))
}

fn listen() {
    thread_local! {
        static LISTENING: RefCell<Option<Box<dyn std::any::Any>>> = const { RefCell::new(None) };
    }
    if LISTENING.with_borrow(Option::is_some) {
        return;
    }
    let listening = relay::on_topic("files", |ended| {
        let text = |name: &str| ended.get(name).and_then(|value| value.as_str()).map(|text| Str::from(text.to_owned()));
        if let Some(name) = text("saved") {
            toast_commands::success(tr!("Saved {name}", name = name));
        } else if let Some(failed) = text("failed") {
            toast_commands::error(failed);
        }
    });
    LISTENING.set(Some(Box::new(listening)));
}

/// The bytes at `src` as base64, and what they are; or Relay's own words for why it did not come.
async fn read(src: &str) -> Result<Result<(String, String), String>, JsValue> {
    let options = web_sys::RequestInit::new();
    options.set_credentials(web_sys::RequestCredentials::Omit);
    let response = JsFuture::from(dom::window().fetch_with_str_and_init(src, &options)).await?;
    let response: web_sys::Response = response.dyn_into()?;
    if !response.ok() {
        let reason = JsFuture::from(response.text()?).await?.as_string().unwrap_or_default();
        if is_relay_media_url(src) && !reason.is_empty() {
            return Ok(Err(reason));
        }
        return Err(format!("HTTP {}", response.status()).into());
    }
    let blob: web_sys::Blob = JsFuture::from(response.blob()?).await?.dyn_into()?;
    let reader = web_sys::FileReader::new()?;
    let ended = js_sys::Promise::new(&mut |resolve, _| reader.set_onloadend(Some(&resolve)));
    reader.read_as_data_url(&blob)?;
    JsFuture::from(ended).await?;
    let data = reader.result()?.as_string().ok_or("The file could not be read.")?;
    Ok(Ok((data.split_once(',').map(|(_, data)| data.to_owned()).unwrap_or_default(), blob.type_())))
}

async fn save_in_relay(src: &str, name: &str) {
    match read(src).await {
        Ok(Err(reason)) => {
            toast_commands::error(reason);
        }
        Ok(Ok((data, content_type))) => {
            listen();
            let what = serde_json::json!({
                "name": saved_name(name, &content_type), "attachment": attachment_of(src), "data": data,
            });
            let asked: Result<serde_json::Value, RelayError> = relay::invoke("files.save", &what).await;
            if let Err(error) = asked {
                toast_commands::error(error.message);
            }
        }
        Err(error) => {
            web_sys::console::error_2(&"[relay] could not fetch a file to save".into(), &error);
            toast_commands::error(tr!("Relay could not fetch this file. Try again in a moment."));
        }
    }
}

fn download_via_anchor(src: &str, name: &str) -> Option<()> {
    let document = dom::document();
    let anchor: web_sys::HtmlAnchorElement = document.create_element("a").ok()?.dyn_into().ok()?;
    anchor.set_href(src);
    anchor.set_download(name);
    anchor.set_rel("noopener noreferrer");
    let _ = anchor.set_attribute("data-router-ignore", "true");
    let _ = anchor.style().set_property("display", "none");
    document.body()?.append_child(&anchor).ok()?;
    anchor.click();
    anchor.remove();
    Some(())
}

pub async fn download_file(src: Str, kind: MediaKind, filename: Option<Str>) {
    if src.is_empty() {
        return;
    }
    let name = derive_suggested_name(&src, kind, filename.as_deref());
    let own = src.starts_with("blob:") || src.starts_with("data:") || is_relay_media_url(&src);
    if relay::is_connected() && own {
        save_in_relay(&src, &name).await;
    } else {
        download_via_anchor(&src, &name);
    }
}

/// `createDownloadHandler(src, type)()`
pub fn download(src: Str, kind: MediaKind, filename: Option<Str>) {
    view::spawn(download_file(src, kind, filename));
}

pub fn is_media_download_hidden(channel_id: Option<Id>, kind: MediaKind) -> bool {
    if matches!(kind, MediaKind::Audio | MediaKind::File) {
        return false;
    }
    let post = channel_id.and_then(|id| state::channels().get_channel(id)).filter(|channel| channel.is_thread());
    post.and_then(|post| get_post_forum(&post)).is_some_and(|forum| hides_media_downloads(&forum))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_saved_files() {
        assert_eq!(apply_default_extension("cat", MediaKind::Image), "cat.png");
        assert_eq!(apply_default_extension("cat.webp", MediaKind::Gif), "cat.gif");
        assert_eq!(saved_name("voice.webm", "audio/ogg; codecs=opus"), "voice.ogg");
        assert_eq!(attachment_of("http://a/media/attachments/123?x").as_deref(), Some("123"));
    }
}
