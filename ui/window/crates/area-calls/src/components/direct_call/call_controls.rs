// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/dm_channel_view/CallControls.tsx, the style of the voice control bar

use crate::commands::call_commands::{ignore_call, join_call, reject_call};
use crate::hooks::use_call_header_state::ControlsVariant;
use base::{tr, Id};
use icons::{BellSlashIcon, PhoneIcon, Weight, XIcon};
use ui::{Button, ButtonVariant};
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn phone(flx: &'static str) -> Node {
    jsx! { <PhoneIcon size={rem_from_px(16)} weight={Weight::Fill} data-flx={format!("channel.channel-view.dm-channel-view.render-call-controls.{flx}")} /> }
}

#[component]
fn CallControlButton(
    label: Str,
    icon: Node,
    on_click: Option<Callback>,
    submitting: bool,
    #[default(ButtonVariant::Secondary)] variant: ButtonVariant,
) -> Node {
    let click = move |_: MouseEvent| {
        if let Some(on_click) = &on_click {
            on_click.run();
        }
    };
    jsx! {
        <Button variant={variant} leftIcon={icon} onClick={click} submitting={submitting}
            data-flx="channel.channel-view.dm-channel-view.render-secondary-call-button.button.click">{label}</Button>
    }
}

#[component]
pub fn CallControls(controls: ControlsVariant, channel: Id, is_device_in_room: bool) -> Node {
    let join = Callback::new(move |()| join_call(channel));
    match controls {
        ControlsVariant::Incoming => {
            let x = jsx! { <XIcon size={rem_from_px(18)} weight={Weight::Bold} data-flx="channel.channel-view.dm-channel-view.render-call-controls.x-icon" /> };
            let bell = jsx! { <BellSlashIcon size={rem_from_px(18)} weight={Weight::Fill} data-flx="channel.channel-view.dm-channel-view.render-call-controls.bell-slash-icon" /> };
            jsx! {
                <>
                    <CallControlButton label={tr!("Accept")} icon={phone("phone-icon")} onClick={Some(join)} />
                    <CallControlButton label={tr!("Decline")} icon={x} variant={ButtonVariant::Danger}
                        onClick={Some(Callback::new(move |()| reject_call(channel)))} />
                    <CallControlButton label={tr!("Ignore")} icon={bell} onClick={Some(Callback::new(move |()| ignore_call(channel)))} />
                </>
            }
        }
        ControlsVariant::Join => jsx! {
            <CallControlButton label={tr!("Join call")} icon={phone("phone-icon--3")} variant={ButtonVariant::Primary} onClick={Some(join)} />
        },
        ControlsVariant::Connecting => jsx! {
            <CallControlButton label={tr!("Connecting...")} icon={phone("phone-icon--5")} submitting={true} />
        },
        ControlsVariant::InCall if !is_device_in_room => jsx! {
            <CallControlButton label={tr!("Join on this device")} icon={phone("phone-icon--7")} onClick={Some(join)} />
        },
        ControlsVariant::InCall | ControlsVariant::Hidden => Node::Empty,
    }
}
