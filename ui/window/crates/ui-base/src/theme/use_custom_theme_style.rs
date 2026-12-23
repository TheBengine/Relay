// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/hooks/useCustomThemeStyle.ts

use super::attachment_cdn_url::{attachment_url_expires_at, ATTACHMENT_URL_REFRESH_MARGIN_MS};
use super::rem_from_px::clear_rem_scale;
use super::theme_css_url_gate::{gate_theme_css, sign_gated_css, SignedUrls, ThemeCssGatePolicy, ThemeCssGateResult};
use super::theme_css_utils::resolve_theme_css_references;
use super::theme_library::ThemeLibraryAsset;
use super::use_theme_css_variables::{head, sync_theme_color_meta};
use crate::utils::futures::{join_all, wait_at_most};
use crate::utils::{js::trim, json};
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use view::js_sys::{Date, Promise};
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;

const CUSTOM_THEME_STYLE_ID: &str = "fluxer-custom-theme-style";
const INSTANCE_CUSTOM_CSS_ID: &str = "fluxer-instance-custom-css";
const SHEET_PREPARE_WAIT_MS: i32 = 1_500;
const UNSIGNED_URL_RETRY_MS: f64 = 300_000.0;
const SIGNING_TIMEOUT_RETRY_MS: f64 = 5_000.0;
const MAX_TIMER_DELAY_MS: f64 = 2_147_483_647.0;

type Refresh = Rc<dyn Fn(Str) -> Pin<Box<dyn Future<Output = Str>>>>;
thread_local! {
    static REFRESH: RefCell<Option<Refresh>> = const { RefCell::new(None) };
}

/// For the owner of messages: `AttachmentUrlRefresher.refresh`, which gives an attachment's address with a
/// signature that is valid now, or the same address again.
pub fn refresh_attachment_urls_with<F: Future<Output = Str> + 'static>(refresh: impl Fn(Str) -> F + 'static) {
    REFRESH.set(Some(Rc::new(move |url| Box::pin(refresh(url)))));
}

/// Whether this is a style element of the user or the instance, which copies of the page's styles leave out.
pub fn is_user_stylesheet(element: &web::Element) -> bool {
    [CUSTOM_THEME_STYLE_ID, INSTANCE_CUSTOM_CSS_ID].contains(&element.id().as_str())
}

fn by_id(id: &str) -> Option<web::Element> {
    dom::document().get_element_by_id(id)
}

fn styles_changed() {
    let applied = by_id(CUSTOM_THEME_STYLE_ID).is_some() || by_id(INSTANCE_CUSTOM_CSS_ID).is_some();
    if let Some(root) = dom::document().document_element() {
        let _ = root.class_list().toggle_with_force("user-stylesheets", applied);
    }
    sync_theme_color_meta();
    clear_rem_scale(None);
}

/// Puts `css` into the style element with this id; a new one goes before `before`, or last in `<head>`.
fn write_style(id: &str, css: &str, before: Option<web::Element>) {
    let existing = by_id(id);
    let Some(style) = existing.clone().or_else(|| dom::document().create_element("style").ok()) else { return };
    style.set_id(id);
    style.set_text_content(Some(css));
    if let (None, Some(head)) = (existing, head()) {
        let _ = head.insert_before(&style, before.as_deref());
    }
}

/// The CSS of the instance. With `gated_origins`, addresses in it may only lead there; `None` checks nothing.
pub fn use_instance_custom_css(css: Option<Str>, gated_origins: Option<Vec<String>>) {
    use_layout_effect((css.clone(), gated_origins.clone()), move || {
        let css = css.as_deref().map(trim).unwrap_or_default();
        let css = match gated_origins {
            Some(instance_origins) if !css.is_empty() => {
                gate_theme_css(css, &ThemeCssGatePolicy { instance_origins, ..Default::default() }).css
            }
            _ => css.to_string(),
        };
        if !css.is_empty() {
            write_style(INSTANCE_CUSTOM_CSS_ID, &css, by_id(CUSTOM_THEME_STYLE_ID));
        } else if let Some(existing) = by_id(INSTANCE_CUSTOM_CSS_ID) {
            existing.remove();
        } else {
            return;
        }
        styles_changed();
    });
}

/// What [`use_custom_theme_style`] needs. The callbacks count as they are when the CSS is applied.
#[derive(Clone)]
pub struct CustomThemeStyle {
    /// `theme_profile().active_theme_css()`; `None` while the user has switched all CSS off.
    pub enabled_theme_css: Option<Str>,
    /// `theme_profile().custom_theme_css()`
    pub custom_theme_css: Option<Str>,
    /// `theme_library().assets()`
    pub assets: Rc<Vec<ThemeLibraryAsset>>,
    /// `theme_library().revision()`
    pub revision: u32,
    pub media_endpoint: Str,
    pub trusted_sites: Vec<Str>,
    pub on_missing_references: Callback<Vec<Str>>,
    pub on_blocked_url: Callback<Str>,
    pub on_css_rejected: Callback<bool>,
}

struct Sheet {
    css: String,
    policy: ThemeCssGatePolicy,
    kept_media_urls: Vec<String>,
    signed_urls: SignedUrls,
}

struct Request {
    css: String,
    options: CustomThemeStyle,
}

#[derive(Default)]
struct Applier {
    pending: RefCell<Option<Request>>,
    running: Cell<bool>,
    disposed: Cell<bool>,
    object_urls: RefCell<Vec<String>>,
    sheet: RefCell<Option<Rc<Sheet>>>,
    resign_due: Cell<bool>,
    resign_at: Cell<Option<f64>>,
    resign_timer: RefCell<Option<Timer>>,
}

fn revoke(urls: Vec<String>) {
    for url in urls {
        let _ = web::Url::revoke_object_url(&url);
    }
}

impl Applier {
    /// `None` keeps the addresses of the user's files that are in use.
    fn write(&self, css: &str, object_urls: Option<Vec<String>>) {
        let existing = by_id(CUSTOM_THEME_STYLE_ID);
        if css.is_empty() {
            if let Some(existing) = existing {
                existing.remove();
            }
        } else if existing.and_then(|style| style.text_content()).as_deref() != Some(css) {
            write_style(CUSTOM_THEME_STYLE_ID, css, None);
        }
        if let Some(object_urls) = object_urls {
            revoke(self.object_urls.replace(object_urls));
        }
        styles_changed();
    }
    fn clear_schedule(&self) {
        self.resign_timer.take();
        self.resign_at.set(None);
        self.resign_due.set(false);
    }
    fn clear(&self) {
        self.clear_schedule();
        self.sheet.take();
        self.write("", Some(Vec::new()));
    }
    fn is_stale(&self) -> bool {
        self.disposed.get() || self.pending.borrow().is_some()
    }

    fn start(self: &Rc<Self>) {
        if !self.running.replace(true) {
            view::spawn(self.clone().drain());
        }
    }
    fn request_resign(self: &Rc<Self>) {
        if !self.disposed.get() && self.sheet.borrow().is_some() {
            self.resign_due.set(true);
            self.start();
        }
    }
    fn resign_if_overdue(self: &Rc<Self>) {
        if self.resign_at.get().is_some_and(|at| Date::now() >= at) {
            self.request_resign();
        }
    }
    fn schedule_resign(self: &Rc<Self>, urls: &[String], retry_ms: f64) {
        self.clear_schedule();
        if urls.is_empty() {
            return;
        }
        let now = Date::now();
        let at = urls.iter().fold(now + MAX_TIMER_DELAY_MS, |at, url| {
            let due = attachment_url_expires_at(url).map_or(now, |end| end - ATTACHMENT_URL_REFRESH_MARGIN_MS);
            at.min(if due > now { due } else { now + retry_ms })
        });
        self.resign_at.set(Some(at));
        let applier = Rc::downgrade(self);
        self.resign_timer.replace(Some(Timer::after((at - now) as i32, move || {
            if let Some(applier) = applier.upgrade() {
                applier.request_resign();
            }
        })));
    }

    /// Signs what is kept, waits a moment for its pictures and puts it on the page; `None` when something newer waits.
    async fn publish(self: &Rc<Self>, sheet: Rc<Sheet>, object_urls: Option<Vec<String>>) -> Published {
        let last = self.sheet.borrow().as_ref().map(|sheet| sheet.signed_urls.clone()).unwrap_or_default();
        let (signed_urls, timed_out) = sign(&sheet.kept_media_urls, &last).await;
        if self.is_stale() {
            return Published::Stale(object_urls);
        }
        let last = sign_gated_css(&sheet.css, &sheet.policy, &signed_urls);
        if last.rejected {
            return Published::Done(last, object_urls);
        }
        wait_at_most(SHEET_PREPARE_WAIT_MS, join_all(last.kept_media_urls.iter().map(|url| preload_image(url)))).await;
        if self.is_stale() {
            return Published::Stale(object_urls);
        }
        let (css, policy) = (sheet.css.clone(), sheet.policy.clone());
        let kept_media_urls = sheet.kept_media_urls.clone();
        self.sheet.replace(Some(Rc::new(Sheet { css, policy, kept_media_urls, signed_urls })));
        self.write(&last.css, object_urls);
        let retry = if timed_out { SIGNING_TIMEOUT_RETRY_MS } else { UNSIGNED_URL_RETRY_MS };
        self.schedule_resign(&last.kept_media_urls, retry);
        Published::Done(last, None)
    }

    async fn apply(self: &Rc<Self>, Request { css, options }: Request) {
        let resolved = resolve_theme_css_references(&css, &options.assets);
        let policy = ThemeCssGatePolicy {
            media_endpoint: options.media_endpoint.clone(),
            object_urls: resolved.object_urls.clone(),
            trusted_sites: options.trusted_sites.clone(),
            ..Default::default()
        };
        let gated = gate_theme_css(&resolved.css, &policy);
        for url in &gated.blocked {
            options.on_blocked_url.call(url.into());
        }
        let published = if gated.rejected {
            Published::Done(gated, Some(resolved.object_urls))
        } else {
            let (css, kept_media_urls) = (gated.css, gated.kept_media_urls);
            let sheet = Sheet { css, policy, kept_media_urls, signed_urls: Vec::new() };
            self.publish(Rc::new(sheet), Some(resolved.object_urls)).await
        };
        let last = match published {
            Published::Stale(urls) => return revoke(urls.unwrap_or_default()),
            Published::Done(last, urls) => {
                revoke(urls.unwrap_or_default());
                last
            }
        };
        if last.rejected {
            let text = "[useCustomThemeStyle] Custom theme CSS did not settle after filtering and was not applied";
            web::console::error_1(&text.into());
            if !self.is_stale() {
                self.clear();
            }
        }
        options.on_css_rejected.call(last.rejected);
        if !resolved.missing.is_empty() {
            let names = resolved.missing.join(", ");
            let text = "[useCustomThemeStyle] Custom theme CSS has unresolved file references";
            web::console::warn_2(&text.into(), &names.into());
        }
        options.on_missing_references.call(resolved.missing);
    }

    async fn drain(self: Rc<Self>) {
        while !self.disposed.get() {
            let request = self.pending.take();
            match request {
                Some(request) if request.css.is_empty() => {
                    self.clear();
                    request.options.on_css_rejected.call(false);
                    request.options.on_missing_references.call(Vec::new());
                }
                Some(request) => self.apply(request).await,
                None if self.resign_due.replace(false) => {
                    let sheet = self.sheet.borrow().clone();
                    if let Some(sheet) = sheet {
                        if let Published::Done(ThemeCssGateResult { rejected: true, .. }, _) =
                            self.publish(sheet, None).await
                        {
                            self.clear();
                        }
                    }
                }
                None => break,
            }
        }
        self.running.set(false);
    }
}

enum Published {
    /// Not put on the page: the addresses that were made for it.
    Stale(Option<Vec<String>>),
    /// The addresses are given back when it was refused.
    Done(ThemeCssGateResult, Option<Vec<String>>),
}

async fn sign(urls: &[String], last: &SignedUrls) -> (SignedUrls, bool) {
    let refresh = REFRESH.with_borrow(Clone::clone);
    let signed = join_all(urls.iter().map(|url| {
        let refresh = refresh.clone();
        async move {
            let fresh = match refresh {
                Some(refresh) => wait_at_most(SHEET_PREPARE_WAIT_MS, refresh(url.into())).await,
                None => Some(url.into()),
            };
            let late = fresh.is_none();
            let newer = fresh.filter(|fresh| **fresh != **url).map(|fresh| fresh.to_string());
            let before = || last.iter().find(|(of, _)| of == url).map(|(_, signed)| signed.clone());
            (url.clone(), newer.or_else(before).unwrap_or_else(|| url.clone()), late)
        }
    }))
    .await;
    let timed_out = signed.iter().any(|(.., late)| *late);
    (signed.into_iter().map(|(url, signed, _)| (url, signed)).collect(), timed_out)
}

async fn preload_image(url: &str) {
    let Ok(image) = web::HtmlImageElement::new() else { return };
    let loaded = Promise::new(&mut |done, _| {
        image.set_onload(Some(&done));
        image.set_onerror(Some(&done));
        image.set_src(url);
    });
    let _ = JsFuture::from(loaded).await;
}

/// Puts the CSS of the user's themes and their own CSS into `<head>`, checked and with the user's files in it,
/// and keeps the signed addresses in it valid. In the window's outermost component, after `use_instance_custom_css`.
pub fn use_custom_theme_style(options: CustomThemeStyle) {
    let applier = use_ref(Rc::<Applier>::default);
    let requested = use_ref(String::new);
    let on_blocked = use_latest({
        let blocked = options.on_blocked_url.clone();
        move |url: Str| blocked.call(url)
    });
    use_effect((), move || {
        Listener::new(&dom::document(), "securitypolicyviolation", move |event: web::Event| {
            let url = json::text_field(&event, "blockedURI").unwrap_or_default();
            if !url.is_empty() && requested.with(|css| css.contains(&url)) {
                on_blocked.call(url.into());
            }
        })
    });
    use_effect((), move || {
        let applier = applier.get();
        applier.disposed.set(false);
        let wake = |kind| {
            let applier = applier.clone();
            Listener::new(&dom::window(), kind, move |_: web::Event| applier.resign_if_overdue())
        };
        let wakes = (wake("focus"), wake("online"));
        move || {
            drop(wakes);
            applier.disposed.set(true);
            applier.pending.take();
            applier.clear_schedule();
            applier.sheet.take();
            revoke(applier.object_urls.take());
        }
    });
    let deps = (
        (options.enabled_theme_css.clone(), options.custom_theme_css.clone(), options.assets.clone()),
        (options.revision, options.media_endpoint.clone(), options.trusted_sites.clone()),
    );
    use_layout_effect(deps, move || {
        let applier = applier.get();
        let parts = [&options.enabled_theme_css, &options.custom_theme_css];
        let parts = parts.map(|css| css.as_deref().map(trim).unwrap_or_default());
        let css = parts.into_iter().filter(|css| !css.is_empty()).collect::<Vec<_>>().join("\n\n");
        requested.set(css.clone());
        let is_empty = css.is_empty();
        applier.pending.replace(Some(Request { css, options }));
        if is_empty {
            applier.clear();
        }
        applier.start();
    });
}
