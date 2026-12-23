// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/{AppBadgeCount,AppNotificationBadge}.ts and the parts of favico.js 0.3.10 they use

// Without `setUnreadBadge` (Fluxer's desktop app has it, Relay's has not), `navigator.setAppBadge` (for pages
// installed as an app) and other accounts signed in at the same time (Relay has one).

use super::set_document_title_badge;
use base::constants::user_constants::relationship_types::INCOMING_REQUEST;
use state::app::runtime_document_branding::{find_active_icon_link, get_document_favicons};
use state::{guild_read_state, notification, relationships, runtime_config};
use std::cell::RefCell;
use std::f64::consts::TAU;
use view::prelude::*;
use web::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlImageElement};

/// What stands in the red spot.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Badge {
    None,
    Unread,
    Count(u32),
}

fn compute_app_badge(total_count: u32, show_unread: bool) -> Badge {
    match (total_count, show_unread) {
        (1.., _) => Badge::Count(total_count),
        (0, true) => Badge::Unread,
        _ => Badge::None,
    }
}

/// The icon in the head and its address before anything was painted on it.
struct Icon {
    link: Element,
    href: String,
    source: Option<Str>,
    /// Kept while the picture is loading.
    image: HtmlImageElement,
    on_load: Option<Listener>,
}
thread_local! { static ICON: RefCell<Option<Icon>> = const { RefCell::new(None) }; }

impl Icon {
    fn find(source: Option<Str>) -> Option<Icon> {
        let link = find_active_icon_link()?;
        let href = link.get_attribute("href")?;
        let image = HtmlImageElement::new().ok()?;
        image.set_cross_origin(Some("anonymous"));
        image.set_src(&href);
        Some(Icon { link, href, source, image, on_load: None })
    }

    fn restore(&self) {
        if self.link.get_attribute("href").is_some_and(|href| href.starts_with("data:")) {
            _ = self.link.set_attribute("href", &self.href);
        }
    }

    fn show(&mut self, badge: Badge) {
        let (image, link) = (self.image.clone(), self.link.clone());
        let paint = move || {
            if let Some(url) = painted(&image, badge) {
                _ = link.set_attribute("href", &url);
            }
        };
        self.on_load = None;
        if self.image.complete() && self.image.natural_width() > 0 {
            paint();
        } else {
            self.on_load = Some(Listener::new(&self.image, "load", move |_: web::Event| paint()));
        }
    }
}

/// `A.circle` of favico.js, at the end of the animation "none".
fn painted(image: &HtmlImageElement, badge: Badge) -> Option<String> {
    let canvas: HtmlCanvasElement = dom::document().create_element("canvas").ok()?.unchecked_into();
    let side = |length: u32| if length > 0 { length } else { 32 };
    let (width, height) = (side(image.width()), side(image.height()));
    canvas.set_width(width);
    canvas.set_height(height);
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.unchecked_into();
    let (width, height) = (f64::from(width), f64::from(height));
    context.draw_image_with_html_image_element_and_dw_and_dh(image, 0.0, 0.0, width, height).ok()?;
    let (text, count) = match badge {
        Badge::None => return canvas.to_data_url_with_type("image/png").ok(),
        Badge::Unread => ("•".to_string(), 0),
        Badge::Count(count) => (shown_count(count), count),
    };
    let (mut x, y, mut w, h) = (0.4 * width, 0.4 * height, 0.6 * width, 0.6 * height);
    let digits = count.to_string().len();
    match digits {
        0 | 1 => (),
        2 => (x, w) = (x - 0.4 * w, 1.4 * w),
        _ => (x, w) = (x - 0.65 * w, 1.65 * w),
    }
    context.begin_path();
    context.set_font(&format!("bold {}px sans-serif", (h * if count > 99 { 0.85 } else { 1.0 }).floor()));
    context.set_text_align("center");
    if digits > 1 {
        let round = h / 2.0;
        context.move_to(x + w / 2.0, y);
        context.line_to(x + w - round, y);
        context.quadratic_curve_to(x + w, y, x + w, y + round);
        context.quadratic_curve_to(x + w, y + h, x + w - round, y + h);
        context.line_to(x + round, y + h);
        context.quadratic_curve_to(x, y + h, x, y + round);
        context.quadratic_curve_to(x, y, x + round, y);
    } else {
        context.arc(x + w / 2.0, y + h / 2.0, h / 2.0, 0.0, TAU).ok()?;
    }
    context.set_fill_style_str("rgba(221,0,0,1)");
    context.fill();
    context.set_fill_style_str("rgba(255,255,255,1)");
    let lift = if count > 999 { 0.2 } else { 0.15 };
    context.fill_text(&text, (x + w / 2.0).floor(), (y + h - lift * h).floor()).ok()?;
    canvas.to_data_url_with_type("image/png").ok()
}

fn shown_count(count: u32) -> String {
    match count {
        0..=999 => count.to_string(),
        1000..=9999 => format!("{}k+", count / 1000),
        _ => "9k+".into(),
    }
}

fn set_favicon_badge(badge: Badge, source: Option<Str>) {
    ICON.with_borrow_mut(|icon| {
        if icon.as_ref().is_some_and(|icon| icon.source != source) {
            icon.take().inspect(Icon::restore);
        }
        if icon.is_none() && badge != Badge::None {
            *icon = Icon::find(source);
        }
        if let Some(icon) = icon {
            icon.show(badge);
        }
    });
}

#[component]
pub fn AppBadge() -> Node {
    let config = runtime_config();
    let requests = if config.friends_disabled() {
        0
    } else {
        relationships().get_relationships().iter().filter(|relationship| relationship.kind == INCOMING_REQUEST).count() as u32
    };
    let total_count = guild_read_state().mention_count_across_guilds(config.direct_messages_disabled()) + requests;
    let show_unread = guild_read_state().any_guild_unread() && notification().unread_message_badge_enabled();
    let badge = compute_app_badge(total_count, show_unread);
    let snapshot = config.get_snapshot_or_null();
    let favicons = get_document_favicons(snapshot.as_ref().map(|snapshot| &*snapshot.app_public));
    let source = favicons.dark.filter(|_| ui_base::theme::theme().system_prefers_dark()).or(favicons.light);
    use_effect((badge_key(badge), source.clone()), move || set_favicon_badge(badge, source));
    use_effect((total_count, show_unread), move || set_document_title_badge(total_count, show_unread));
    use_effect((), || || {
        let source = ICON.with_borrow(|icon| icon.as_ref().and_then(|icon| icon.source.clone()));
        set_favicon_badge(Badge::None, source);
        set_document_title_badge(0, false);
    });
    Node::Empty
}

fn badge_key(badge: Badge) -> i64 {
    match badge {
        Badge::None => 0,
        Badge::Unread => -1,
        Badge::Count(count) => count.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges() {
        assert_eq!(compute_app_badge(2, true), Badge::Count(2));
        assert_eq!(compute_app_badge(0, true), Badge::Unread);
        assert_eq!(compute_app_badge(0, false), Badge::None);
        assert_eq!([7, 1234, 56789].map(shown_count), ["7", "1k+", "9k+"]);
    }
}
