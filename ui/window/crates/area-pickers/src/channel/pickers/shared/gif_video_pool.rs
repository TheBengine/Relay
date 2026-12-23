// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/GifVideoPool.tsx

use shared::use_animated_media_playback::get_animated_media_playback_allowed;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web::HtmlVideoElement;

/// A video element, used again for another video when its tile is gone.
pub struct PooledVideo {
    pub element: HtmlVideoElement,
    play_request: Cell<u32>,
    pending: Cell<u32>,
    /// Pause when this request has begun to play.
    pause_after: Cell<u32>,
}

impl PooledVideo {
    fn spawn() -> Option<Rc<Self>> {
        let element: HtmlVideoElement = dom::document().create_element("video").ok()?.dyn_into().ok()?;
        element.set_autoplay(false);
        element.set_loop(true);
        element.set_muted(true);
        for name in ["playsinline", "webkit-playsinline"] {
            let _ = element.set_attribute(name, "");
        }
        element.set_preload("auto");
        element.set_controls(false);
        let style = element.style();
        for (name, value) in [("width", "100%"), ("height", "100%"), ("object-fit", "cover"), ("display", "block")] {
            let _ = style.set_property(name, value);
        }
        Some(Rc::new(Self { element, play_request: Cell::new(0), pending: Cell::new(0), pause_after: Cell::new(0) }))
    }

    fn recycle(&self) {
        let _ = self.element.remove_attribute("src");
        self.element.load();
        self.element.remove();
    }

    pub fn safe_play(self: &Rc<Self>) {
        if !get_animated_media_playback_allowed() {
            return;
        }
        let request = self.play_request.get() + 1;
        self.play_request.set(request);
        let Ok(playing) = self.element.play() else { return };
        self.pending.set(request);
        let this = self.clone();
        view::spawn(async move {
            let _ = JsFuture::from(playing).await;
            if this.pending.get() == request {
                this.pending.set(0);
            }
            if this.pause_after.get() == request && this.play_request.get() == request {
                this.pause_after.set(0);
                let _ = this.element.pause();
            }
        });
    }

    /// Pausing while it is about to play would be an error of the browser.
    pub fn safe_pause(&self) {
        if self.pending.get() != 0 {
            self.pause_after.set(self.play_request.get());
        } else {
            let _ = self.element.pause();
        }
    }
}

#[derive(Default)]
pub struct GifVideoPool {
    idle: RefCell<Vec<Rc<PooledVideo>>>,
    active: RefCell<Vec<Rc<PooledVideo>>>,
    globally_paused: Cell<bool>,
}

impl GifVideoPool {
    pub fn take_element(&self) -> Option<Rc<PooledVideo>> {
        let idle = self.idle.borrow_mut().pop();
        idle.or_else(PooledVideo::spawn)
    }
    pub fn return_element(&self, video: Rc<PooledVideo>) {
        self.unregister_active(&video);
        video.recycle();
        self.idle.borrow_mut().push(video);
    }
    fn drop_all_elements(&self) {
        self.active.take();
        self.idle.take();
    }
    pub fn register_active(&self, video: &Rc<PooledVideo>) {
        self.active.borrow_mut().push(video.clone());
        if self.globally_paused.get() {
            video.safe_pause();
        }
    }
    pub fn unregister_active(&self, video: &Rc<PooledVideo>) {
        self.active.borrow_mut().retain(|known| !Rc::ptr_eq(known, video));
    }
    pub fn pause_all(&self) {
        self.globally_paused.set(true);
        self.active.borrow().iter().for_each(|video| video.safe_pause());
    }
    pub fn resume_all(&self) {
        self.globally_paused.set(false);
        self.active.borrow().iter().for_each(PooledVideo::safe_play);
    }
    pub fn is_globally_paused(&self) -> bool {
        self.globally_paused.get()
    }
}

/// Never another one: compared by address.
#[derive(Clone)]
pub struct Pool(Rc<GifVideoPool>);
impl PartialEq for Pool {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl std::ops::Deref for Pool {
    type Target = GifVideoPool;
    fn deref(&self) -> &GifVideoPool {
        &self.0
    }
}

static GIF_VIDEO_POOL: Context<Pool> = Context::new(|| Pool(Rc::default()));

#[component]
pub fn GifVideoPoolProvider(children: Node) -> Node {
    let pool = use_memo((), || {
        let pool = GifVideoPool::default();
        pool.globally_paused.set(!get_animated_media_playback_allowed());
        Pool(Rc::new(pool))
    });
    use_effect((), with!((pool) move || move || pool.drop_all_elements()));
    GIF_VIDEO_POOL.provide(pool, children)
}

pub fn use_gif_video_pool() -> Pool {
    use_context(&GIF_VIDEO_POOL)
}
