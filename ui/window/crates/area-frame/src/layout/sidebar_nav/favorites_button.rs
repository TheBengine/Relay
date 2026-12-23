// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/FavoritesButton.tsx

use super::guild_list_indicator::resolve_guild_list_indicator_bar_target;
use crate::awaiting::rail_items::{
    favorites_guild_context_menu, open_context_menu_from_event, select_channel, use_hover, validated_favorites_channel,
    
};
use crate::hooks::use_context_menu_hover_state::use_context_menu_hover_state;
use base::{tr, Id};
use css::GuildsLayout as styles;
use icons::StarIcon;
use router::use_location;
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::motion::{self, AnimatePresence, Ease, Transition};
use ui_base::tooltip::{Tooltip, TooltipPosition, TooltipSize};
use view::prelude::*;
use view::LazyText;

const FAVORITES_ROUTE: &str = "/channels/@favorites";

#[component]
pub fn FavoritesButton(class_name: Option<Str>) -> Node {
    let (hover_ref, is_hovering) = use_hover();
    let button_ref = use_ref(|| None::<web::HtmlButtonElement>);
    let icon_ref = use_ref(|| None::<HtmlElement>);
    let context_menu_open = use_context_menu_hover_state(button_ref, true);
    let is_selected = use_location().pathname().starts_with(FAVORITES_ROUTE);
    let should_show_hover_state = is_hovering || context_menu_open;
    let indicator_target = resolve_guild_list_indicator_bar_target(is_selected, should_show_hover_state);
    let is_active = should_show_hover_state || is_selected;
    if !accessibility().show_favorites() {
        return Node::Empty;
    }
    jsx! {
        <Tooltip position={TooltipPosition::Right} size={TooltipSize::Large} text={LazyText::Text(tr!("Favourites"))}>
            <FocusRing offset={Offset::all(-2.0)} focusTarget={button_ref} ringTarget={icon_ref} data-flx="app.sidebar-nav.favorites-button.focus-ring">
                <button
                    type="button"
                    className={cx![styles::fluxerButton, (context_menu_open, styles::contextMenuHover), class_name]}
                    aria-label={tr!("Favourites")}
                    aria-current={is_selected.then_some("page")}
                    data-guild-list-focus-item="true"
                    onClick={|| select_channel(Id::FAVORITES, validated_favorites_channel())}
                    onContextMenu={|e: MouseEvent| {
                        e.prevent_default();
                        e.stop_propagation();
                        open_context_menu_from_event(&e, favorites_guild_context_menu);
                    }}
                    ref={hover_ref}
                    ref={button_ref}
                    data-flx="app.sidebar-nav.favorites-button.fluxer-button.select"
                >
                    <AnimatePresence>
                        {is_active.then(|| jsx! {
                            <div className={styles::guildIndicator} data-flx="app.sidebar-nav.favorites-button.guild-indicator">
                                <motion::Span
                                    className={styles::guildIndicatorBar}
                                    initial={false}
                                    animate={indicator_target}
                                    exit={ui_base::target! { "opacity" => 0 }}
                                    transition={Transition::tween(0.2).ease([0.25, 0.1, 0.25, 1.0])}
                                    data-flx="app.sidebar-nav.favorites-button.guild-indicator-bar"
                                />
                            </div>
                        })}
                    </AnimatePresence>
                    <div className={styles::relative} data-flx="app.sidebar-nav.favorites-button.relative">
                        <motion::Div
                            ref={icon_ref}
                            className={cx![styles::fluxerButtonIcon, (is_selected, styles::fluxerButtonIconSelected)]}
                            animate={ui_base::target! { "border-radius" => if is_active { "30%" } else { "50%" } }}
                            initial={false}
                            transition={Transition::tween(0.07).ease(Ease::EaseOut)}
                            data-flx="app.sidebar-nav.favorites-button.fluxer-button-icon"
                        >
                            <StarIcon weight="fill" className={styles::favoritesIcon} data-flx="app.sidebar-nav.favorites-button.favorites-icon" />
                        </motion::Div>
                    </div>
                </button>
            </FocusRing>
        </Tooltip>
    }
}
