// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListActionButton.tsx

use crate::awaiting::rail_items::{use_hover};
use crate::hooks::use_context_menu_hover_state::use_context_menu_hover_state;
use css::{GuildListActionButton as styles, GuildsLayout as guild_styles};
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::motion::{self, Ease, Transition};
use ui_base::tooltip::{Tooltip, TooltipPosition, TooltipSize};
use view::prelude::*;
use view::LazyText;

#[component]
pub fn GuildListActionButton(
    label: Str,
    tooltip: Callback<(), Node>,
    icon: Node,
    on_click: Callback,
    on_context_menu: Callback<MouseEvent>,
    has_dialog_popup: bool,
    button_data_flx: &'static str,
    data_flx: &'static str,
) -> Node {
    let (hover_ref, is_hovering) = use_hover();
    let button_ref = use_ref(|| None::<web::HtmlButtonElement>);
    let icon_ref = use_ref(|| None::<HtmlElement>);
    let context_menu_open = use_context_menu_hover_state(button_ref, true);
    let should_show_hover_state = is_hovering || context_menu_open;
    let radius = ui_base::target! { "border-radius" => if should_show_hover_state { "30%" } else { "50%" } };
    let duration = if accessibility().use_reduced_motion() { 0.0 } else { 0.07 };
    jsx! {
        <div className={cx![guild_styles::createGuildButton, (context_menu_open, guild_styles::contextMenuHover)]}
            data-flx={format!("{data_flx}.div")}>
            <Tooltip position={TooltipPosition::Right} size={TooltipSize::Large} text={LazyText::Make(tooltip)}>
                <FocusRing offset={Offset::all(-2.0)} focusTarget={button_ref} ringTarget={icon_ref} data-flx={format!("{data_flx}.focus-ring")}>
                    <button
                        type="button"
                        aria-label={label}
                        aria-haspopup={has_dialog_popup.then_some("dialog")}
                        data-guild-list-focus-item="true"
                        onClick={move || on_click.run()}
                        onContextMenu={on_context_menu}
                        className={styles::button}
                        ref={hover_ref}
                        ref={button_ref}
                        data-flx={button_data_flx}
                    >
                        <motion::Div
                            ref={icon_ref}
                            className={guild_styles::createGuildButtonIcon}
                            animate={&radius}
                            initial={&radius}
                            transition={Transition::tween(duration).ease(Ease::EaseOut)}
                            data-flx={format!("{data_flx}.div--2")}
                        >
                            {icon}
                        </motion::Div>
                    </button>
                </FocusRing>
            </Tooltip>
        </div>
    }
}
