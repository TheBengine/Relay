// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/upload/CloudUpload.ts

//! How large a picture or a film on this computer is, and the film's first image.

use crate::member::guild_members::later::promise;
use crate::messaging::upload::local_attachment_preview_utils::get_scaled_media_dimensions;
use base::Str;
use host::timers::Timer;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::{dom, Listener};
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, Event, HtmlCanvasElement, HtmlImageElement, HtmlVideoElement, Url};

const LOCAL_MEDIA_PROBE_TIMEOUT_MS: f64 = 10_000.0;

#[derive(Default)]
pub struct Media {
    pub width: f64,
    pub height: f64,
    pub thumbnail_url: Option<Str>,
}
type Answer = Result<Media, Str>;

/// The first answer counts, also when it is "too late".
fn once() -> (Rc<dyn Fn(Answer)>, Rc<Cell<bool>>, impl std::future::Future<Output = Answer>, Timer) {
    let (resolver, answer) = promise();
    let (resolver, settled) = (RefCell::new(Some(resolver)), Rc::new(Cell::new(false)));
    let done = settled.clone();
    let settle: Rc<dyn Fn(Answer)> = Rc::new(move |answer| {
        done.set(true);
        let resolver = resolver.borrow_mut().take();
        if let Some(resolver) = resolver {
            resolver.resolve(answer);
        }
    });
    let late = settle.clone();
    let timer = Timer::after(LOCAL_MEDIA_PROBE_TIMEOUT_MS, move || late(Err("it took too long".into())));
    (settle, settled, answer, timer)
}

pub async fn get_image_dimensions(source_url: &str) -> Answer {
    let image = HtmlImageElement::new().map_err(|_| Str::from("no picture"))?;
    let (settle, _, answer, _timer) = once();
    let _loaded = Listener::new(&image, "load", {
        let (settle, image) = (settle.clone(), image.clone());
        move |_: Event| {
            settle(Ok(Media { width: image.natural_width().into(), height: image.natural_height().into(), thumbnail_url: None }))
        }
    });
    let _failed = Listener::new(&image, "error", move |_: Event| settle(Err("it is no picture".into())));
    image.set_src(source_url);
    let answer = answer.await;
    let _ = image.remove_attribute("src");
    answer
}

pub async fn get_video_data(file: &web_sys::File) -> Answer {
    let url = Url::create_object_url_with_blob(file).map_err(|_| Str::from("no address for it"))?;
    let answer = probe_video(&url).await;
    let _ = Url::revoke_object_url(&url);
    answer
}

fn create<T: JsCast>(tag: &str) -> Result<T, Str> {
    dom::document().create_element(tag).ok().and_then(|element| element.dyn_into().ok()).ok_or_else(|| format!("no {tag}").into())
}

async fn probe_video(url: &str) -> Answer {
    let video: HtmlVideoElement = create("video")?;
    let canvas: HtmlCanvasElement = create("canvas")?;
    let context = canvas.get_context("2d").ok().flatten().and_then(|context| context.dyn_into::<CanvasRenderingContext2d>().ok());
    let (settle, settled, answer, _timer) = once();
    let size = {
        let video = video.clone();
        move || (f64::from(video.video_width()), f64::from(video.video_height()))
    };
    let _metadata = Listener::new(&video, "loadedmetadata", {
        let (settle, size, video, can_draw) = (settle.clone(), size.clone(), video.clone(), context.is_some());
        move |_: Event| {
            let (width, height) = size();
            if !can_draw || get_scaled_media_dimensions(width, height).0 == 0.0 {
                settle(Ok(Media { width, height, thumbnail_url: None }));
            } else {
                video.set_current_time(0.0);
            }
        }
    });
    let capturing = Cell::new(false);
    let draw: Rc<dyn Fn()> = Rc::new({
        let (settle, video) = (settle.clone(), video.clone());
        move || {
            let Some(context) = context.as_ref().filter(|_| !settled.get() && !capturing.get()) else { return };
            let (width, height) = size();
            let (to_width, to_height) = get_scaled_media_dimensions(width, height);
            if to_width == 0.0 {
                return;
            }
            capturing.set(true);
            canvas.set_width(to_width as u32);
            canvas.set_height(to_height as u32);
            let _ = context.draw_image_with_html_video_element_and_dw_and_dh(&video, 0.0, 0.0, to_width, to_height);
            let (settle, settled) = (settle.clone(), settled.clone());
            let made = Closure::once_into_js(move |blob: Option<web_sys::Blob>| {
                if !settled.get() {
                    let thumbnail_url = blob.and_then(|blob| Url::create_object_url_with_blob(&blob).ok()).map(Into::into);
                    settle(Ok(Media { width, height, thumbnail_url }));
                }
            });
            let _ = canvas.to_blob_with_type_and_encoder_options(made.unchecked_ref(), "image/jpeg", &0.8.into());
        }
    });
    let drawn = |kind| {
        let draw = draw.clone();
        Listener::new(&video, kind, move |_: Event| draw())
    };
    let _frames = (drawn("loadeddata"), drawn("seeked"));
    let _failed = Listener::new(&video, "error", move |_: Event| settle(Err("it cannot be played".into())));
    video.set_muted(true);
    video.set_src(url);
    let answer = answer.await;
    let _ = video.remove_attribute("src");
    video.load();
    answer
}
