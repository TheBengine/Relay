// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_header_components/ChannelPinsButton.tsx

use super::channel_pins_popout::ChannelPinsPopout;
use base::tr;
use css::ChannelHeader as styles;
use icons::PushPinIcon;
use shared::notification_dot::NotificationDot;
use shared::ChannelHeaderIcon;
use state::component_bus::CHANNEL_PINS_OPEN;
use state::input::keybind_commands::KeybindCommand;
use state::{read_states, Channel};
use std::rc::Rc;
use ui_base::floating::Placement;
use ui_base::popover::{use_popout, Popout, PopoutRender};
use view::prelude::*;
use view::IntoCleanup;

#[component]
pub fn ChannelPinsButton(channel: Rc<Channel>) -> Node {
    let id = channel.id;
    let popout = format!("channel-pins-{id}");
    let is_open = use_popout(popout.clone());
    let has_unread_pins = read_states().has_unread_pins(id);
    let label = if has_unread_pins { tr!("Pinned messages, unread pinned messages") } else { tr!("Pinned messages") };
    let subscribe = use_callback(id, move |toggle: Callback| {
        let asked = move |channel: Option<_>| {
            if channel == Some(id) {
                toggle.run();
            }
        };
        CHANNEL_PINS_OPEN.subscribe(asked).into_cleanup()
    });
    let render = move |popout: PopoutRender| jsx! { <ChannelPinsPopout channel={channel.clone()} onClose={popout.on_close} /> };
    jsx! {
        <div className={styles::iconButtonWrapper} data-flx="channel.channel-header-components.channel-pins-button.icon-button-wrapper--2">
            <Popout uniqueId={popout} render={render} position={Placement::BOTTOM_END} subscribe={subscribe}>
                <ChannelHeaderIcon icon={PushPinIcon::ICON} label={label} isSelected={is_open} aria-haspopup={true}
                    keybindAction={KeybindCommand::ChatTogglePins}
                    data-flx="channel.channel-header-components.channel-pins-button.channel-header-icon" />
            </Popout>
            {has_unread_pins.then(|| jsx! {
                <NotificationDot className={styles::unreadPinIndicator}
                    data-flx="channel.channel-header-components.channel-pins-button.unread-pin-indicator" />
            })}
        </div>
    }
}
