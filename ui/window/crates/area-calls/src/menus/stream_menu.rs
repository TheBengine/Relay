// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/VoiceParticipantStreamMenuBuilder.tsx and
// voice/commands/VoiceDiagnosticsCommands.ts

// The sound of a shared screen has no volume of its own here: Relay's engine plays it, and the page never hears of it.
// Windows for one stream ("Pop out stream") are not offered by Relay.

use super::screen_share_preview_info_modal::open_screen_share_preview_privacy_modal;
use crate::engine::connection::connection;
use crate::relay::call_state::relay_call_state;
use crate::relay::participants::participants;
use crate::state::voice_settings::{voice_settings, ViewSetting};
use base::{tr, Id};
use serde_json::json;
use ::state::runtime_config;
use ui::action_menu::context_menu_icons::TurnOffStreamIcon;
use ui::action_menu::{menu_group, CheckboxItem, MenuData, MenuEntry, MenuGroup, MenuItem, SubMenu};
use ui::commands::{text_copy_commands, toast_commands};
use view::prelude::*;

/// What Relay's page knows of the call. The present window also lists what its unused browser engine would do.
pub fn copy_voice_diagnostics() {
    let text = rx::untracked(|| {
        let call = relay_call_state();
        let people = participants().all();
        let count = |on: fn(&crate::relay::participants::CallParticipant) -> bool| people.iter().filter(|one| on(one)).count();
        json!({
            "schemaVersion": 1,
            "createdAt": js_sys::Date::new_0().to_iso_string().as_string(),
            "statsForNerds": {
                "phase": format!("{:?}", call.phase()),
                "connected": connection().connected(),
                "line": call.connection().map(|line| json!({
                    "headline": line.headline, "quality": format!("{:?}", line.quality), "explanation": line.explanation,
                })),
                "muted": call.muted(),
                "deafened": call.deafened(),
                "camera": call.camera(),
                "sharing": call.sharing(),
                "hardwareScreen": call.hardware_screen(),
                "participants": people.len(),
                "cameras": count(|one| one.camera),
                "screens": count(|one| one.screen_share),
            },
            "browser": { "userAgent": web_sys::window().and_then(|window| window.navigator().user_agent().ok()) },
        })
    });
    let text = serde_json::to_string_pretty(&text).unwrap_or_default();
    view::spawn(async move {
        if text_copy_commands::copy(&text, true).await {
            toast_commands::brief_success(tr!("Copied stats JSON to clipboard"));
        }
    });
}

/// The menu of a screen somebody else shares.
pub fn remote_stream_menu(watch: Result<Callback, Callback>, on_close: Callback) -> MenuData {
    let state = match watch {
        Ok(on_watch) => MenuEntry::action(tr!("Watch stream"), with!((on_close) move || {
            on_watch.run();
            on_close.run();
        })),
        Err(on_stop_watching) => MenuEntry::action(tr!("Stop watching"), with!((on_close) move || {
            on_stop_watching.run();
            on_close.run();
        }))
        .icon(jsx! { <TurnOffStreamIcon /> }),
    };
    let copy = MenuEntry::action(tr!("Copy stats JSON"), with!((on_close) move || {
        on_close.run();
        copy_voice_diagnostics();
    }));
    vec![menu_group![state], menu_group![MenuEntry::submenu(tr!("More options"), vec![copy])]]
}

/// The end of the menu of one's own shared screen.
#[component]
pub fn VoiceParticipantOwnStreamMenuTail(guild: Option<Id>, on_close: Callback) -> Node {
    let list = move |()| {
        let set = |setting: ViewSetting| move |on: bool| voice_settings().set(setting, on);
        let privacy = with!((on_close) move || {
            on_close.run();
            open_screen_share_preview_privacy_modal();
        });
        let copy = with!((on_close) move || {
            on_close.run();
            copy_voice_diagnostics();
        });
        jsx! {
            <MenuGroup>
                <CheckboxItem checked={voice_settings().is(ViewSetting::ShowMyOwnScreenShare)} onCheckedChange={set(ViewSetting::ShowMyOwnScreenShare)}>
                    {tr!("Show my screen share")}
                </CheckboxItem>
                <CheckboxItem checked={voice_settings().is(ViewSetting::PauseOwnScreenSharePreviewOnUnfocus)}
                    onCheckedChange={set(ViewSetting::PauseOwnScreenSharePreviewOnUnfocus)}>
                    {tr!("Pause preview when {productName} isn't focused", productName = runtime_config().product_name())}
                </CheckboxItem>
                {guild.is_none().then(|| jsx! { <MenuItem onClick={privacy}>{tr!("Screen share privacy")}</MenuItem> })}
                <MenuItem onClick={copy}>{tr!("Copy stats JSON")}</MenuItem>
            </MenuGroup>
        }
    };
    jsx! { <MenuGroup><SubMenu label={tr!("More options")} render={list} /></MenuGroup> }
}
