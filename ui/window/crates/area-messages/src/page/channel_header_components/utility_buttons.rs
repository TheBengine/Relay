// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_header_components/UtilityButtons.tsx, without the developers' button,
// and features/ui/components/icons/InboxIcon.tsx (Apache-2.0, Google LLC)

use base::{texts, tr};
use shared::ChannelHeaderIcon;
use state::component_bus::INBOX_OPEN;
use state::input::keybind_commands::KeybindCommand;
use state::slots;
use ui_base::floating::Placement;
use ui_base::popover::{use_popout, Popout, PopoutRender};
use ui_base::theme::rem_from_px;
use view::prelude::*;
use view::IntoCleanup;

icons::icons! { InboxIcon = inbox_icon }

fn inbox_icon(props: icons::IconProps, rest: Attrs) -> Node {
    let size = match props.size.as_deref().map(str::parse::<f64>) {
        None => rem_from_px(24),
        Some(Ok(size)) => rem_from_px(size),
        Some(Err(_)) => props.size.clone().unwrap_or_default(),
    };
    jsx! {
        <svg width={size.clone()} height={size} viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg"
            className={props.class_name.clone()} aria-hidden={true} data-flx="ui.icons.inbox-icon.svg" {..rest}>
            <path
                d="M19.3333 2H4.15583C2.95333 2 2.01083 2.96417 2.01083 4.16667L2 19.3333C2 20.525 2.95333 21.5 4.15583 21.5H19.3333C20.525 21.5 21.5 20.525 21.5 19.3333V4.16667C21.5 2.96417 20.525 2 19.3333 2ZM19.3333 15H15C15 16.7983 13.5375 18.25 11.75 18.25C9.9625 18.25 8.5 16.7983 8.5 15H4.15583V4.16667H19.3333V15Z"
                fill="currentColor"
                data-flx="ui.icons.inbox-icon.path"
            />
        </svg>
    }
}

const INBOX: &str = "inbox";

#[component]
pub fn InboxButton(class_name: Option<Str>, #[rest] rest: Attrs) -> Node {
    let is_open = use_popout(INBOX);
    let subscribe = use_callback((), |toggle: Callback| INBOX_OPEN.subscribe(move |()| toggle.run()).into_cleanup());
    jsx! {
        <Popout uniqueId={INBOX} render={|_: PopoutRender| slots::INBOX_POPOUT.call(())} position={Placement::BOTTOM_END} subscribe={subscribe}>
            <ChannelHeaderIcon
                icon={InboxIcon::ICON}
                label={tr!(texts::INBOX)}
                className={class_name}
                isSelected={is_open}
                aria-haspopup={true}
                aria-expanded={is_open}
                keybindAction={KeybindCommand::ChatToggleInbox}
                {..rest}
            />
        </Popout>
    }
}
