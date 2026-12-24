// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/BadgeListModal.tsx

use base::tr;
use base::wire::ProfileBadgeResponse;
use css::BadgeListModal as styles;
use state::slots::{self, OpenLink};
use state::user::profile_utils::profile_badge_image_url;
use std::rc::Rc;
use ui::dialogs::{modal, ModalSize};
use view::prelude::*;

/// Opens a link of a badge inside the window when it can.
pub fn open_badge_link(event: &MouseEvent, href: &Str) {
    event.prevent_default();
    slots::OPEN_LINK.call(OpenLink { url: href.clone(), guild_id: None });
}

#[component]
pub fn BadgeListModal(badges: Rc<[ProfileBadgeResponse]>, data_flx: Str) -> Node {
    let flx = |part: &str| format!("{data_flx}.{part}");
    let item = |badge: &ProfileBadgeResponse| {
        let details = badge.details.value();
        let picture = match profile_badge_image_url(badge) {
            Some(url) => jsx! {
                <img src={url} alt="" loading="lazy" decoding="async" className={styles::image} data-flx={flx("image")} />
            },
            None => jsx! {
                <span className={styles::caption} aria-hidden="true" data-flx={flx("caption")}>{badge.caption.clone()}</span>
            },
        };
        let lines = details.map(|details| details.lines.clone()).unwrap_or_default();
        let quote = badge.quote.value().filter(|quote| !quote.is_empty());
        let body = jsx! {
            <>
                {picture}
                <span className={styles::text} data-flx={flx("text")}>
                    <span className={styles::title} data-flx={flx("title")}>
                        {details.map_or(&badge.label, |details| &details.title)}
                    </span>
                    {lines.iter().map(|line| jsx! {
                        <span key={line} className={styles::line} data-flx={flx("line")}>{line}</span>
                    }).collect::<Vec<_>>()}
                    {quote.map(|quote| jsx! {
                        <span className={styles::quote} dir="auto" data-flx={flx("quote")}>{format!("\"{quote}\"")}</span>
                    })}
                </span>
            </>
        };
        let body = match badge.href.clone().filter(|href| !href.is_empty()) {
            Some(href) => jsx! {
                <a href={&href} target="_blank" rel="noopener noreferrer" className={styles::row}
                    onClick={move |event: MouseEvent| open_badge_link(&event, &href)} data-flx={flx("link")}>
                    {body}
                </a>
            },
            None => jsx! { <div className={styles::row} data-flx={flx("row")}>{body}</div> },
        };
        jsx! { <li key={&badge.key} data-flx={flx("item")}>{body}</li> }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx={flx("modal-root")}>
            <modal::Header title={tr!("Badges")} data-flx={flx("modal-header")} />
            <modal::Content data-flx={flx("modal-content")}>
                <ul className={styles::list} data-flx={flx("list")}>{badges.iter().map(item).collect::<Vec<_>>()}</ul>
            </modal::Content>
        </modal::Root>
    }
}
