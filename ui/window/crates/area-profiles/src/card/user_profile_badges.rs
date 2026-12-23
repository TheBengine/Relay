// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/popouts/UserProfileBadges.tsx, without what a badge of a paid plan sells

use super::badge_list_modal::{open_badge_link, BadgeListModal};
use base::tr;
use base::wire::ProfileBadgeResponse;
use css::UserProfileBadges as styles;
use icons::PencilSimpleIcon;
use state::user::profile_utils::profile_badge_image_url;
use std::cell::Cell;
use std::rc::Rc;
use ui::commands::modal_commands::{self, modal};
use ui::utils::image_cache_utils::{has_failed_image, has_image, load_image};
use ui::{Tooltip, TooltipMaxWidth};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;
use view::LazyText;

const BADGE_REVEAL_TIMEOUT_MS: i32 = 1000;
const COMPACT_VISIBLE_BADGES: usize = 7;
const WIDE_VISIBLE_BADGES: usize = 15;

/// All pictures are there, or it has taken too long: they come together.
fn use_badge_images_ready(badges: &[ProfileBadgeResponse]) -> bool {
    let urls: Vec<Str> = badges.iter().filter_map(profile_badge_image_url).collect();
    let settled = urls.iter().all(|url| has_image(url) || has_failed_image(url));
    let ready = use_state(|| None::<Vec<Str>>);
    use_effect((urls.clone(), settled), with!((urls) move || {
        (!settled).then(|| {
            let pending = Rc::new(Cell::new(urls.len()));
            let show = with!((urls) move || ready.set(Some(urls.clone())));
            let settle = with!((show) move || {
                pending.set(pending.get() - 1);
                if pending.get() == 0 {
                    show();
                }
            });
            let calls: Vec<_> = urls.iter().map(|url| load_image(url, settle.clone(), settle.clone())).collect();
            let timer = Timer::after(BADGE_REVEAL_TIMEOUT_MS, show);
            Cleanup::new(move || {
                drop(timer);
                calls.into_iter().for_each(|call_off| call_off());
            })
        })
    }));
    settled || ready.with(|ready| ready.as_ref() == Some(&urls))
}

fn aspect(badge: &ProfileBadgeResponse) -> Option<Style> {
    badge.aspect_ratio.filter(|ratio| *ratio != 0.0).map(|ratio| style! { "width" => "auto", "aspect-ratio" => ratio })
}

fn quoted(quote: &str, flx: String) -> Node {
    jsx! { <span className={styles::detailsQuote} dir="auto" data-flx={flx}>{format!("\"{quote}\"")}</span> }
}

fn tooltip_of(badge: &ProfileBadgeResponse, data_flx: &Str) -> LazyText {
    let (badge, data_flx) = (badge.clone(), data_flx.clone());
    let quote = badge.quote.value().filter(|quote| !quote.is_empty()).cloned();
    if let Some(details) = badge.details.value().cloned() {
        return LazyText::Make(Callback::new(with!((badge, data_flx) move |()| {
            let flx = |part: &str| format!("{data_flx}.tooltip-details{part}");
            jsx! {
                <div className={styles::details} data-flx={flx("")}>
                    {profile_badge_image_url(&badge).map(|url| jsx! {
                        <img src={url} alt="" className={styles::detailsArt} style={aspect(&badge)} data-flx={flx(".art")} />
                    })}
                    <span className={styles::detailsTitle} data-flx={flx(".title")}>{&details.title}</span>
                    {details.lines.iter().map(|line| jsx! {
                        <span key={line} className={styles::detailsLine} data-flx={flx(".line")}>{line}</span>
                    }).collect::<Vec<_>>()}
                    {quote.as_ref().map(|quote| quoted(quote, flx(".quote")))}
                </div>
            }
        })));
    }
    let Some(quote) = quote else { return LazyText::Text(badge.label.clone()) };
    let label = badge.label.clone();
    LazyText::Make(Callback::new(with!((data_flx) move |()| jsx! {
        <div className={styles::details} data-flx={format!("{data_flx}.tooltip-label")}>
            <span data-flx={format!("{data_flx}.tooltip-label.label")}>{&label}</span>
            {quoted(&quote, format!("{data_flx}.tooltip-label.quote"))}
        </div>
    })))
}

#[component]
pub fn UserProfileBadges(
    badges: Rc<[ProfileBadgeResponse]>,
    is_modal: bool,
    max_visible: Option<usize>,
    on_edit_badges: Option<Callback>,
    #[default(Str::Static("user.user-profile-badges"))] data_flx: Str,
) -> Node {
    let limit = max_visible.unwrap_or(if is_modal { WIDE_VISIBLE_BADGES } else { COMPACT_VISIBLE_BADGES });
    let visible = &badges[..badges.len().min(limit)];
    let hidden = badges.len() - visible.len();
    let ready = use_badge_images_ready(visible);
    if badges.is_empty() && on_edit_badges.is_none() {
        return Node::Empty;
    }
    let flx = |part: &str| format!("{data_flx}.{part}");
    let shown = |badge: &ProfileBadgeResponse| {
        let content = match profile_badge_image_url(badge) {
            Some(url) => jsx! {
                <img src={url} alt={badge.accessible_label.value().or(badge.caption.as_ref()).unwrap_or(&badge.label)}
                    className={styles::badgeDesktop} style={aspect(badge)} data-flx={flx("img")} />
            },
            None => jsx! {
                <span className={cx![styles::captionBadge, styles::captionBadgeDesktop]} aria-hidden="true" data-flx={flx("caption")}>
                    {badge.caption.clone()}
                </span>
            },
        };
        let content = match badge.href.clone().filter(|href| !href.is_empty()) {
            Some(href) => jsx! {
                <a href={&href} target="_blank" rel="noopener noreferrer" className={styles::link}
                    onClick={move |event: MouseEvent| open_badge_link(&event, &href)} data-flx={flx("link")}>
                    {content}
                </a>
            },
            None => jsx! { <div className={styles::link} data-flx={flx("static")}>{content}</div> },
        };
        jsx! {
            <Tooltip key={&badge.key} text={tooltip_of(badge, &data_flx)} maxWidth={TooltipMaxWidth::Xl}>
                <FocusRing offset={-2}>{content}</FocusRing>
            </Tooltip>
        }
    };
    let open_list = with!((badges, data_flx) move || {
        let data_flx: Str = format!("{data_flx}.badge-list-modal").into();
        modal_commands::push(modal(with!((badges) move || jsx! { <BadgeListModal badges={&badges} dataFlx={&data_flx} /> })));
    });
    let container = if is_modal { cx![styles::containerModal, styles::containerModalDesktop] } else { cx![styles::containerPopout] };
    jsx! {
        <div className={cx![container, (!ready, styles::pending)]} data-flx={&data_flx}>
            {visible.iter().map(shown).collect::<Vec<_>>()}
            {(hidden > 0).then(|| jsx! {
                <Tooltip text={tr!("Show all badges")}>
                    <FocusRing offset={-2}>
                        <button type="button" className={cx![styles::moreButton, styles::moreButtonDesktop]}
                            aria-label={tr!("{count, plural, one {+# more badge, show all} other {+# more badges, show all}}", count = hidden)}
                            onClick={open_list} data-flx={flx("more-button")}>
                            {tr!("+{count}", count = hidden)}
                        </button>
                    </FocusRing>
                </Tooltip>
            })}
            {on_edit_badges.map(|edit| jsx! {
                <Tooltip text={tr!("Edit badges")}>
                    <FocusRing offset={-2}>
                        <button type="button" className={cx![styles::editButton, styles::badgeDesktop]} aria-label={tr!("Edit badges")}
                            onClick={edit} data-flx={flx("edit-button")}>
                            <PencilSimpleIcon weight="bold" className={styles::editIcon} data-flx={flx("edit-icon")} />
                        </button>
                    </FocusRing>
                </Tooltip>
            })}
        </div>
    }
}
