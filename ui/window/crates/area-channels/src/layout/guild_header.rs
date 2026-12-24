// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/{GuildHeader,GuildHeaderShell}.tsx

use crate::from_slots;
use crate::guild::guild_header_popout::GuildHeaderPopout;
use crate::menus::guild_context_menu::GuildContextMenu;
use base::tr;
use css::GuildHeader as styles;
use icons::CaretDownIcon;
use shared::controls::GuildBadge;
use shared::use_guild_banner_presentation::GuildBannerPresentation;
use state::Guild;
use ui::commands::context_menu_commands;
use ui::utils::use_image_recovery::use_recovering_background_image_url;
use ui_base::floating::Placement;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::motion::{Div, MotionStyle};
use ui_base::popover::{Popout, PopoutRender};
use ui_base::state::popouts;
use std::rc::Rc;
use view::prelude::*;

/// Around whatever stands at the top of a sidebar: a click opens `render`, a right click `on_context_menu`.
#[component]
pub fn GuildHeaderShell(
    popout_id: &'static str,
    render: Callback<PopoutRender, Node>,
    on_context_menu: Callback<MouseEvent>,
    children: Node,
    class_name: Option<Str>,
    trigger_ref: Option<Callback<Option<web::Element>>>,
    aria_label: Str,
) -> Node {
    let is_open = use_computed(popout_id, move || popouts().is_open(popout_id));
    jsx! {
        <Popout uniqueId={popout_id} render={render} position={Placement::BOTTOM}>
            <GuildHeaderTrigger className={class_name}
                onContextMenu={move |event: MouseEvent| {
                    event.prevent_default();
                    event.stop_propagation();
                    on_context_menu.call(event);
                }}
                role="button" aria-label={aria_label} aria-haspopup="menu" aria-expanded={is_open} tabIndex={0} ref={trigger_ref}
                data-flx="app.guild-header-shell.button.context-menu-wrapper">
                {children}
            </GuildHeaderTrigger>
        </Popout>
    }
}

#[component]
fn GuildHeaderTrigger(children: Node, #[rest] rest: Attrs) -> Node {
    let trigger = use_ref(|| None::<HtmlElement>);
    jsx! {
        <FocusRing ringClassName={styles::headerFocusRing} focusTarget={trigger} ringTarget={trigger} offset={Offset::all(0.0)}>
            <div ref={trigger} {..rest}>{children}</div>
        </FocusRing>
    }
}

/// The name of the community, over its banner when it has one, with the menu below it.
#[component]
pub fn GuildHeader(guild: Rc<Guild>, banner: GuildBannerPresentation) -> Node {
    let is_open = use_computed((), || popouts().is_open("guild-header"));
    let banner_image_url = use_recovering_background_image_url(banner.image_url.clone().unwrap_or_default());
    let shows_banner = banner.image_url.is_some();
    let collapses = shows_banner && banner.collapsible;
    let on_banner = shows_banner && !banner.frosted;
    let open_menu = use_callback(guild.clone(), with!((guild) move |event: MouseEvent| {
        context_menu_commands::open_from_event(&event, with!((guild) move |on_close: Callback| jsx! {
            <GuildContextMenu guild={guild.clone()} onClose={on_close} />
        }), Default::default());
    }));
    let render = use_callback(guild.clone(), with!((guild) move |_: PopoutRender| jsx! { <GuildHeaderPopout guild={guild.clone()} /> }));
    let height = px(banner.banner_height);
    let picture = shows_banner.then(|| {
        let image = banner_image_url.map(|url| format!("url({url})"));
        jsx! {
            <Div className={styles::bannerClip}
                style={MotionStyle::from(style! { "height" => height.clone() }).with("y", &banner.clip_shift).with("opacity", &banner.image_opacity)}
                aria-hidden="true" data-flx="app.guild-header.banner-clip">
                <Div className={styles::bannerImage}
                    style={MotionStyle::from(style! { "height" => height, "background-image" => image }).with("y", &banner.image_shift)}
                    data-flx="app.guild-header.banner-image" />
            </Div>
        }
    });
    let glass = collapses.then(|| jsx! {
        <Div className={styles::headerGlass} style={MotionStyle::default().with("opacity", &banner.glass_opacity)}
            data-flx="app.guild-header.header-glass" />
    });
    let hover_ref = banner.hover_ref.clone().filter(|_| !collapses);
    jsx! {
        <div className={styles::headerWrapper} data-flx="app.guild-header.header-wrapper">
            {picture}
            <div ref={hover_ref} onContextMenu={open_menu.clone()}
                className={cx![
                    styles::headerContainer,
                    if shows_banner { styles::headerContainerBanner } else { styles::headerContainerNoBanner },
                    (collapses, styles::headerContainerCollapsing),
                    (!shows_banner && is_open, styles::headerContainerActive),
                    css::NativeDragRegion::nativeDragRegion,
                ]}
                data-flx="app.native-drag-region.native-drag-region-inner.native-drag-region">
                {glass}
                {shows_banner.then(|| jsx! {
                    <Div className={styles::bannerGradient} style={MotionStyle::default().with("opacity", &banner.scrim_opacity)}
                        data-flx="app.guild-header.banner-gradient" />
                })}
                <GuildHeaderShell popoutId="guild-header" render={render} onContextMenu={open_menu} className={styles::headerContent}
                    triggerRef={banner.header_row_ref.clone()}
                    ariaLabel={tr!("Open community menu for {guildName}", guildName = guild.name.clone())}>
                    <GuildBadge features={guild.features.clone()} badgeIds={guild.badge_ids.clone()} visibleCustomBadges={2} />
                    {from_slots::relay_kind_mark(guild.id, 16)}
                    <span className={if on_banner { styles::guildNameWithBanner } else { styles::guildNameDefault }}
                        data-flx="app.guild-header.guild-name">{guild.name.clone()}</span>
                    <CaretDownIcon weight="bold"
                        className={cx![
                            if on_banner { styles::caretIconWithBanner } else { styles::caretIconDefault },
                            (is_open, styles::caretIconOpen),
                        ]}
                        data-flx="app.guild-header.caret-icon" />
                </GuildHeaderShell>
            </div>
        </div>
    }
}
