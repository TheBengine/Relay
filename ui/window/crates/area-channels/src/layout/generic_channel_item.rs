// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GenericChannelItem.tsx, without what no caller gives it (its own name, icon and badges)

use ui_base::dnd::RelativePosition;
use super::channel_reorder_state_machine::ChannelReorderIndicator;
use shared::drop_indicator::DropIndicator;
use css::ChannelItemSurface as surface;
use shared::controls::LongPressable;
use state::input::keyboard_utils::is_keyboard_activation_key;
use ui_base::focus_ring::{FocusRing, Offset};
use view::prelude::*;

/// The surface of a row. `rest` goes on it; what `focus` holds (`aria-*`) goes on the part inside that takes the focus.
#[component]
pub fn GenericChannelItem(
    is_selected: bool,
    is_over: bool,
    drop_indicator: Option<ChannelReorderIndicator>,
    on_click: Option<Callback>,
    on_key_down: Option<Callback<KeyboardEvent>>,
    outer_ref: Option<Callback<Option<web::Element>>>,
    inner_ref: Option<Callback<Option<web::Element>>>,
    class_name: Option<Str>,
    container_class_name: Option<Str>,
    disabled: bool,
    /// On the row and what stands beside it.
    #[default(Style::default())]
    style: Style,
    #[default("button")] role: &'static str,
    #[default(Attrs::new())] focus: Attrs,
    children: Node,
    extra_content: Node,
    #[rest] rest: Attrs,
) -> Node {
    let handle_key_down = with!((on_click) move |event: KeyboardEvent| {
        if let Some(on_key_down) = &on_key_down {
            return on_key_down.call(event);
        }
        let Some(on_click) = on_click.as_ref().filter(|_| !disabled && !event.default_prevented()) else { return };
        if is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            on_click.run();
        }
    });
    jsx! {
        <div className={container_class_name} style={style! { "position" => "relative" }.merge(style)} ref={outer_ref}
            data-flx="app.generic-channel-item.div">
            {extra_content}
            {drop_indicator.filter(|_| is_over).map(|indicator| jsx! { <DropIndicator bottom={indicator.position == RelativePosition::After} isValid={indicator.is_valid} /> })}
            <LongPressable ref={inner_ref} disabled={disabled}
                className={cx![surface::channelItemSurface, (is_selected, surface::channelItemSurfaceSelected), class_name]}
                onClick={on_click.map(|on_click| move || on_click.run())}
                {..rest} data-flx="app.generic-channel-item.long-pressable.click">
                <FocusRing offset={Offset::all(-2.0)} ringClassName={surface::channelItemFocusRing}>
                    <div className={surface::channelItemFocusTarget} onKeyDown={handle_key_down} role={role} tabIndex={0}
                        {..focus} data-channel-list-focus-item="true" data-flx="app.generic-channel-item.focus-target" />
                </FocusRing>
                {children}
            </LongPressable>
        </div>
    }
}
